//! The order that is open.

use std::{collections::BTreeMap, time::Duration};

use pastal_geom::{
    Outline, Point, Um,
    validator::{Flaw, MarkerSpec, PieceId, Rules, ValidMarker, smallest_gap, validate},
};
use pastal_model::{
    Answer, CuttingRoom, Fabric, LayMarker, LayerUse, OrderLine, PatternPiece, Plan, PlanSet,
    Project, ProjectPiece, Question, Ratio, Shrinkage, StylePiece, Unit,
};
use pastal_solver::{Budget, Options, Start};
use pastal_store::{Overview, Store};

use crate::{
    NestError, PlanJob, PlanResult, ProjectError, SearchJob, SearchResult,
    editor::{Edit, Editor},
    import::{Patterns, Reading, apply, match_rule, read_patterns},
    jobs::efficiency,
    view::{
        CheckView, CheckpointView, Cloth, ColourPlies, FlawArea, LayView, LayerView, LeftOutView,
        MarkerPiece, MarkerShapes, MarkerView, NoteView, OrderCard, OrderView, PieceView, PlanView,
        PlansView, Quantities, QuestionKind, QuestionView, Room, RulesView, RunView, ShapeView,
        SizeCount, Stage, UnitQuestionView, ViolationView, from_mm, length, number, percent,
        placements, point, whole,
    },
};

/// Longest name of an order or a colour.
const MAX_NAME: usize = 200;
/// Most lines of an order.
const MAX_LINES: usize = 1_000;
/// Most flaws on a marker.
const MAX_FLAWS: usize = 500;
/// Quality of a flaw. Normal pieces ask for more.
const FLAWED: u8 = 0;
/// Gaps are only measured up to this distance.
const MEASURED_GAP: Um = Um(50_000);

/// The open order: its data, its file, and the markers under work.
#[derive(Debug)]
pub struct Session {
    id: String,
    project: Project,
    content: Vec<u8>,
    store: Store,
    /// Counts the changes.
    revision: u64,
    saved: u64,
    /// Something changed that does not matter to running jobs.
    touched: bool,
    /// The markers that were looked at, by their number.
    editors: BTreeMap<usize, Editor>,
    /// The patterns or the cloth changed, so all markers have to be judged
    /// again.
    judge_again: bool,
    /// Counts the changes of the pieces.
    drawings: u32,
}

impl Session {
    pub(crate) fn new(id: String, project: Project, content: Vec<u8>, store: Store) -> Self {
        Self {
            id,
            project,
            content,
            store,
            revision: 0,
            saved: 0,
            touched: false,
            editors: BTreeMap::new(),
            judge_again: false,
            drawings: 0,
        }
    }

    /// Identifies the order.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Everything that is saved.
    #[must_use]
    pub fn project(&self) -> &Project {
        &self.project
    }

    // Saving

    /// Whether there are changes that were not saved.
    #[must_use]
    pub fn is_dirty(&self) -> bool {
        self.revision != self.saved || self.touched
    }

    /// Saves the changes, if there are any.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written. The file keeps its last state.
    pub fn save(&mut self) -> Result<(), ProjectError> {
        if self.is_dirty() {
            self.store.save(&self.project)?;
            self.saved = self.revision;
            self.touched = false;
        }
        Ok(())
    }

    /// Saves and closes the order.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be written.
    pub fn close(mut self) -> Result<(), ProjectError> {
        self.save()?;
        Ok(self.store.set_in_use(false)?)
    }

    /// Keeps the current state to go back to.
    fn keep(&mut self) -> Result<(), ProjectError> {
        Ok(self.store.add_checkpoint(&self.project)?)
    }

    /// The states to go back to, the latest one first.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read.
    pub fn checkpoints(&self) -> Result<Vec<CheckpointView>, ProjectError> {
        let list = self.store.checkpoints()?.into_iter();
        Ok(list
            .map(|c| CheckpointView {
                id: c.id,
                saved_at: c.saved_at,
            })
            .collect())
    }

    /// Goes back to an earlier state. The current one is kept, too.
    ///
    /// # Errors
    ///
    /// Fails if there is no such state.
    pub fn restore(&mut self, id: i64) -> Result<(), ProjectError> {
        let earlier = self.store.checkpoint(id)?;
        self.keep()?;
        self.project = earlier;
        self.editors.clear();
        self.drawings += 1;
        self.revision += 1;
        Ok(())
    }

    // Patterns

    /// Reads the pattern file again, with other decisions.
    fn read_again(&mut self) -> Result<Option<UnitQuestionView>, ProjectError> {
        let source = self.project.source.clone();
        match read_patterns(&self.content, source, &self.project.pieces)? {
            Reading::Done(patterns) => {
                take_patterns(&mut self.project, *patterns);
                self.patterns_changed();
                Ok(None)
            }
            Reading::UnitNeeded(question) => Ok(Some(question.into())),
        }
    }

    fn patterns_changed(&mut self) {
        self.revision += 1;
        self.judge_again = true;
        self.drawings += 1;
        if let Some(plans) = &mut self.project.plans {
            plans.outdated = true;
        }
    }

    /// Changes the unit of the pattern file.
    ///
    /// # Errors
    ///
    /// Fails if a piece cannot be used in this unit.
    pub fn set_unit(&mut self, unit: Unit) -> Result<(), ProjectError> {
        let earlier = self.project.source.unit.replace(unit);
        self.read_again().map(drop).inspect_err(|_| {
            self.project.source.unit = earlier;
        })
    }

    /// Decides about an unknown layer.
    ///
    /// # Errors
    ///
    /// Fails if there is no such layer.
    pub fn set_layer(&mut self, name: &str, decision: LayerUse) -> Result<(), ProjectError> {
        let earlier = self.project.source.layers.clone();
        let mut layers = self.project.source.layers.iter_mut();
        let layer = layers.find(|layer| layer.name == name);
        layer.ok_or(ProjectError::Unknown)?.decision = Some(decision);
        self.read_again().map(drop).inspect_err(|_| {
            self.project.source.layers = earlier;
        })
    }

    fn piece(&mut self, piece: u32) -> Result<&mut ProjectPiece, ProjectError> {
        let index = usize::try_from(piece).map_err(|_| ProjectError::Unknown)?;
        let piece = self.project.pieces.get_mut(index);
        piece.ok_or(ProjectError::Unknown)
    }

    /// Changes several pieces, or none of them if one cannot be changed.
    fn change_pieces(
        &mut self,
        pieces: &[u32],
        change: impl Fn(&mut ProjectPiece) -> Result<(), ProjectError>,
    ) -> Result<(), ProjectError> {
        let earlier = self.project.pieces.clone();
        for piece in pieces {
            if let Err(error) = self.piece(*piece).and_then(&change) {
                self.project.pieces = earlier;
                return Err(error);
            }
        }
        if self.project.pieces != earlier {
            self.patterns_changed();
        }
        Ok(())
    }

    /// Answers the first open question of this kind for each of these pieces,
    /// for example for all sizes at once.
    ///
    /// # Errors
    ///
    /// Fails if a piece does not have such a question.
    pub fn answer(
        &mut self,
        pieces: &[u32],
        question: QuestionKind,
        answer: Answer,
    ) -> Result<(), ProjectError> {
        self.change_pieces(pieces, |entry| {
            let mut open = entry.open.iter().copied();
            let open = open.find(|q| QuestionKind::from(*q) == question);
            apply(entry, open.ok_or(ProjectError::Answer)?, answer)
        })
    }

    /// Takes the answers of this kind back, so that the question is open
    /// again.
    ///
    /// # Errors
    ///
    /// Fails if there is no such piece.
    pub fn take_back(
        &mut self,
        pieces: &[u32],
        question: QuestionKind,
    ) -> Result<(), ProjectError> {
        self.change_pieces(pieces, |entry| {
            let left_out = |(q, a): &(Question, Answer)| {
                QuestionKind::from(*q) == question && *a == Answer::LeaveOut
            };
            entry.included |= entry.answered.iter().any(left_out);
            entry
                .answered
                .retain(|(q, _)| QuestionKind::from(*q) != question);
            Ok(())
        })?;
        self.read_again().map(drop)
    }

    /// Chooses whether pieces are cut.
    ///
    /// # Errors
    ///
    /// Fails if there is no such piece.
    pub fn set_included(&mut self, pieces: &[u32], included: bool) -> Result<(), ProjectError> {
        self.change_pieces(pieces, |entry| {
            entry.included = included;
            Ok(())
        })
    }

    /// Changes how pieces may lie.
    ///
    /// # Errors
    ///
    /// Fails if there is no such piece or if a value is out of range.
    pub fn set_rules(&mut self, pieces: &[u32], rules: RulesView) -> Result<(), ProjectError> {
        if !(0.0..=45.0).contains(&rules.max_tilt) {
            return Err(ProjectError::Input {
                field: "max_tilt",
                min: 0.0,
                max: 45.0,
            });
        }
        self.change_pieces(pieces, |entry| {
            let known = &mut entry.piece.rules;
            known.any_quarter_turn = rules.any_quarter_turn;
            known.max_tilt = (rules.max_tilt * 1_000.0).round() as i32;
            known.min_quality = u8::from(!rules.accepts_flaws);
            if rules.matched != known.stripe.is_some() {
                known.stripe = rules.matched.then(|| match_rule(&entry.piece.pattern));
            }
            Ok(())
        })
    }

    // Cloth, order and cutting room

    /// Changes the name of the order.
    ///
    /// # Errors
    ///
    /// Fails if the name is empty or too long.
    pub fn set_name(&mut self, name: &str) -> Result<(), ProjectError> {
        self.project.name = text("name", name)?;
        self.revision += 1;
        Ok(())
    }

    /// Changes the cloth and the spreading.
    ///
    /// # Errors
    ///
    /// Fails if a value is out of range.
    pub fn set_cloth(&mut self, cloth: &Cloth) -> Result<(), ProjectError> {
        let (fabric, spreading, min_gap) = read_cloth(cloth)?;
        let project = &mut self.project;
        if (&project.fabric, project.spreading, project.min_gap) != (&fabric, spreading, min_gap) {
            project.fabric = fabric;
            project.spreading = spreading;
            project.min_gap = min_gap;
            self.patterns_changed();
        }
        Ok(())
    }

    /// Changes the ordered quantities. Lines with the same size and colour are
    /// added up, and empty lines are dropped.
    ///
    /// # Errors
    ///
    /// Fails if a size is not known or if a value is out of range.
    pub fn set_order(&mut self, lines: &[Quantities]) -> Result<(), ProjectError> {
        if lines.len() > MAX_LINES {
            return Err(ProjectError::Input {
                field: "lines",
                min: 0.0,
                max: MAX_LINES as f64,
            });
        }
        let sizes = self.project.sizes();
        let mut order: Vec<OrderLine> = Vec::new();
        for line in lines.iter().filter(|line| line.quantity > 0) {
            if !sizes.contains(&line.size) {
                return Err(ProjectError::Unknown);
            }
            let colour = text("colour", &line.colour)?;
            let mut known = order.iter_mut();
            let same = known.find(|l| l.size == line.size && l.colour == colour);
            let quantity = match same {
                Some(same) => {
                    same.quantity = same.quantity.saturating_add(line.quantity);
                    same.quantity
                }
                None => {
                    order.push(OrderLine {
                        size: line.size.clone(),
                        colour,
                        quantity: line.quantity,
                    });
                    line.quantity
                }
            };
            whole("quantity", quantity, 1, 100_000)?;
        }
        if self.project.order != order {
            self.project.order = order;
            self.order_changed();
        }
        Ok(())
    }

    /// Changes what the cutting room can do.
    ///
    /// # Errors
    ///
    /// Fails if a value is out of range.
    pub fn set_room(&mut self, room: &Room) -> Result<(), ProjectError> {
        let room = CuttingRoom {
            max_plies: whole("max_plies", room.max_plies, 1, 1_000)?,
            max_length: length("max_length", room.max_length, 500.0, 50_000.0)?,
            max_garments: whole("max_garments", room.max_garments, 1, 30)?,
            under: percent("under", room.under, 50.0)?,
            over: percent("over", room.over, 100.0)?,
            end_loss: length("end_loss", room.end_loss, 0.0, 1_000.0)?,
            lay_cost: length("lay_cost", room.lay_cost, 0.0, 1_000_000.0)?,
        };
        if self.project.room != room {
            self.project.room = room;
            self.order_changed();
        }
        Ok(())
    }

    /// The markers stay valid, but the plan does not fit any more.
    fn order_changed(&mut self) {
        self.revision += 1;
        if let Some(plans) = &mut self.project.plans {
            plans.outdated = true;
        }
    }

    // Planning

    /// Prepares planning. `restarts` is the number of parallel searches.
    ///
    /// # Errors
    ///
    /// Fails if decisions about the patterns are missing.
    pub fn plan_job(&self, restarts: u32) -> Result<PlanJob, ProjectError> {
        let open = self.project.open_questions();
        if open > 0 {
            return Err(ProjectError::OpenQuestions(open));
        }
        Ok(PlanJob {
            revision: self.revision,
            pieces: self.project.style_pieces(),
            project: self.project.clone(),
            restarts,
        })
    }

    /// Takes over the plans.
    ///
    /// # Errors
    ///
    /// Fails if the order was changed since the job was prepared.
    pub fn accept_plan(&mut self, result: PlanResult) -> Result<(), ProjectError> {
        if result.revision != self.revision {
            return Err(ProjectError::Changed);
        }
        self.keep()?;
        self.project.plans = Some(PlanSet {
            planned: result.planned,
            chosen: 0,
            outdated: false,
        });
        self.project.markers = result.markers;
        self.editors.clear();
        self.revision += 1;
        Ok(())
    }

    /// Chooses one of the plans.
    ///
    /// # Errors
    ///
    /// Fails if there is no such plan.
    pub fn choose_plan(&mut self, plan: u32) -> Result<(), ProjectError> {
        let plans = self.project.plans.as_mut().ok_or(ProjectError::Unknown)?;
        let index = usize::try_from(plan).map_err(|_| ProjectError::Unknown)?;
        if index >= plans.planned.plans.len() {
            return Err(ProjectError::Unknown);
        }
        if plans.chosen != index {
            plans.chosen = index;
            self.revision += 1;
        }
        Ok(())
    }

    pub(crate) fn chosen_plan(&self) -> Option<&Plan> {
        let plans = self.project.plans.as_ref()?;
        plans.planned.plans.get(plans.chosen)
    }

    /// The numbers of the markers of the chosen plan, without repetitions.
    #[must_use]
    pub fn markers_in_use(&self) -> Vec<u32> {
        let mut used = Vec::new();
        for lay in self.chosen_plan().into_iter().flat_map(|plan| &plan.lays) {
            if let Some(marker) = self.marker_for(&lay.ratio)
                && !used.contains(&number(marker))
            {
                used.push(number(marker));
            }
        }
        used
    }

    pub(crate) fn marker_for(&self, ratio: &Ratio) -> Option<usize> {
        let mut markers = self.project.markers.iter();
        markers.position(|marker| marker.ratio == *ratio)
    }

    // Markers

    fn spec(&self, marker: &LayMarker) -> Result<MarkerSpec, ProjectError> {
        let pieces = self.project.style_pieces();
        let order = self.project.marker_order(&pieces, &marker.ratio);
        Ok(order.spec().map_err(NestError::Order)?)
    }

    /// The marker and its editor, judged by the current rules.
    fn editor(&mut self, marker: u32) -> Result<(usize, &mut Editor), ProjectError> {
        if self.judge_again {
            for index in self.editors.keys().copied().collect::<Vec<_>>() {
                let entry = &self.project.markers[index];
                let spec = self.spec(entry)?;
                if let Some(editor) = self.editors.get_mut(&index) {
                    editor.set_spec(spec, &entry.marker);
                }
            }
            self.judge_again = false;
        }
        let index = usize::try_from(marker).map_err(|_| ProjectError::Unknown)?;
        let entry = self.project.markers.get(index);
        let entry = entry.ok_or(ProjectError::Unknown)?;
        if !self.editors.contains_key(&index) {
            let editor = Editor::new(self.spec(entry)?, &entry.marker);
            self.editors.insert(index, editor);
        }
        let editor = self.editors.get_mut(&index).ok_or(ProjectError::Unknown)?;
        Ok((index, editor))
    }

    /// Changes a marker.
    ///
    /// # Errors
    ///
    /// Fails if a piece is locked or does not exist.
    pub fn edit(&mut self, marker: u32, edit: &Edit) -> Result<MarkerView, ProjectError> {
        self.editor(marker)?;
        let index = usize::try_from(marker).map_err(|_| ProjectError::Unknown)?;
        let entry = &mut self.project.markers[index];
        let editor = self.editors.get_mut(&index).ok_or(ProjectError::Unknown)?;
        let before = entry.exported.then(|| entry.marker.clone());
        editor.apply(entry, edit)?;
        entry.exported = before.is_some_and(|before| before == entry.marker);
        self.revision += 1;
        self.marker(marker)
    }

    /// What would be wrong if a piece lay somewhere else. Changes nothing.
    ///
    /// # Errors
    ///
    /// Fails if there is no such piece or if a value is out of range.
    pub fn probe(
        &mut self,
        marker: u32,
        placement: u32,
        x: f64,
        y: f64,
        degrees: f64,
    ) -> Result<Vec<ViolationView>, ProjectError> {
        self.editor(marker)?;
        let index = usize::try_from(marker).map_err(|_| ProjectError::Unknown)?;
        let entry = &self.project.markers[index];
        let editor = self.editors.get(&index).ok_or(ProjectError::Unknown)?;
        let violations = editor.probe(&entry.marker, placement, x, y, degrees)?;
        Ok(violations.iter().map(ViolationView::from).collect())
    }

    /// Prepares a search that improves a marker. Locked pieces stay in place.
    /// The search is limited by time, so its result cannot be repeated.
    ///
    /// # Errors
    ///
    /// Fails if there is no such marker or if the time is out of range.
    pub fn search_job(
        &mut self,
        marker: u32,
        seconds: u32,
        restarts: u32,
    ) -> Result<SearchJob, ProjectError> {
        let seconds = whole("seconds", seconds, 1, 3_600)?;
        let revision = self.revision;
        let (index, editor) = self.editor(marker)?;
        let spec = editor.spec.clone();
        let entry = &self.project.markers[index];
        // Another seed than last time, so that searching again can help.
        let seed = entry.run.as_ref().map_or(1, |run| run.seed.wrapping_add(1));
        Ok(SearchJob {
            revision,
            index,
            spec,
            start: Start {
                marker: Some(entry.marker.clone()),
                locked: entry.locked.clone(),
            },
            options: Options {
                seed,
                restarts,
                budget: Budget::Time(Duration::from_secs(seconds.into())),
            },
        })
    }

    /// Takes over the marker that a search found, unless a valid marker is
    /// already at least as short.
    ///
    /// # Errors
    ///
    /// Fails if the order was changed since the job was prepared.
    pub fn accept_search(&mut self, result: SearchResult) -> Result<MarkerView, ProjectError> {
        if result.revision != self.revision {
            return Err(ProjectError::Changed);
        }
        let marker = number(result.index);
        let (index, editor) = self.editor(marker)?;
        let valid = editor.violations.is_empty();
        if !valid || result.marker.length < self.project.markers[index].marker.length {
            self.keep()?;
            let entry = &mut self.project.markers[index];
            let editor = self.editors.get_mut(&index).ok_or(ProjectError::Unknown)?;
            editor.replace(entry, result.marker, Some(result.run));
            entry.exported = false;
            self.revision += 1;
        }
        self.marker(marker)
    }

    /// A marker that may be exported, with the rules that it satisfies.
    ///
    /// # Errors
    ///
    /// Fails if the plan is out of date or if the marker breaks a rule.
    pub fn valid_marker(&mut self, marker: u32) -> Result<(MarkerSpec, ValidMarker), ProjectError> {
        if self.project.plans.as_ref().is_none_or(|p| p.outdated) {
            return Err(ProjectError::Outdated);
        }
        let (index, editor) = self.editor(marker)?;
        let spec = editor.spec.clone();
        let marker = self.project.markers[index].marker.clone();
        match validate(&spec, marker) {
            Ok(valid) => Ok((spec, valid)),
            Err(violations) => Err(ProjectError::NotValid(violations.len())),
        }
    }

    /// The patterns by their number, enlarged by the shrinkage.
    pub(crate) fn enlarged(&self) -> Result<BTreeMap<PieceId, PatternPiece>, ProjectError> {
        let shrinkage = self.project.fabric.shrinkage;
        let pieces = self.project.pieces.iter().enumerate();
        pieces
            .filter(|(_, entry)| entry.included)
            .map(|(id, entry)| {
                let pattern = shrinkage.enlarge(&entry.piece.pattern)?;
                Ok((PieceId(number(id)), pattern))
            })
            .collect()
    }

    /// Remembers that a file was made from a marker.
    pub(crate) fn mark_exported(&mut self, marker: u32) -> Result<(), ProjectError> {
        let index = usize::try_from(marker).map_err(|_| ProjectError::Unknown)?;
        let entry = self.project.markers.get_mut(index);
        let entry = entry.ok_or(ProjectError::Unknown)?;
        self.touched |= !entry.exported;
        entry.exported = true;
        Ok(())
    }

    // Views

    /// The order, without its markers.
    ///
    /// # Errors
    ///
    /// Fails if the markers do not fit the patterns any more.
    pub fn view(&mut self) -> Result<OrderView, ProjectError> {
        let plans = self.plans_view()?;
        let stage = match &plans {
            _ if self.project.open_questions() > 0 => Stage::Patterns,
            _ if self.project.order.is_empty() => Stage::Cloth,
            Some(set) if !set.outdated => {
                let plan = usize::try_from(set.chosen).ok();
                let plan = plan.and_then(|chosen| set.plans.get(chosen));
                let broken = |plan: &PlanView| plan.lays.iter().any(|lay| lay.violations > 0);
                if plan.is_some_and(broken) {
                    Stage::Marker
                } else {
                    Stage::Ready
                }
            }
            _ => Stage::Plan,
        };
        let project = &self.project;
        Ok(OrderView {
            id: self.id.clone(),
            name: project.name.clone(),
            file_name: project.source.file_name.clone(),
            unit: project.source.unit.map(Into::into),
            stage,
            open_questions: number(project.open_questions()),
            drawings: self.drawings,
            pieces: project.pieces.iter().map(piece_view).collect(),
            layers: project
                .source
                .layers
                .iter()
                .map(|layer| LayerView {
                    name: layer.name.clone(),
                    elements: number(layer.elements),
                    decision: layer.decision.map(Into::into),
                })
                .collect(),
            notes: project
                .notes
                .iter()
                .map(|note| NoteView {
                    piece: note.piece.map(|p| p.0),
                    kind: note.kind.clone(),
                    values: note.values.clone(),
                })
                .collect(),
            left_out: project
                .left_out
                .iter()
                .map(|l| LeftOutView {
                    block: l.block.clone(),
                    reason: l.reason.clone(),
                })
                .collect(),
            sizes: project.sizes(),
            cloth: cloth_view(project),
            order: quantities(&project.order),
            room: room_view(&project.room),
            plans,
        })
    }

    /// The drawings of all pieces as in the file, with the grain along x.
    #[must_use]
    pub fn drawings(&self) -> Vec<ShapeView> {
        let pieces = self.project.pieces.iter();
        pieces.map(|p| (&p.piece.pattern).into()).collect()
    }

    /// The plans with the current lengths of their markers.
    fn plans_view(&mut self) -> Result<Option<PlansView>, ProjectError> {
        let Some(set) = self.project.plans.clone() else {
            return Ok(None);
        };
        let mut plans = Vec::new();
        for plan in &set.planned.plans {
            plans.push(self.plan_view(plan, set.outdated)?);
        }
        Ok(Some(PlansView {
            plans,
            chosen: number(set.chosen),
            outdated: set.outdated,
            all_ratios: set.planned.all_ratios,
            proven: set.planned.proven,
            nested: number(set.planned.nested),
        }))
    }

    pub(crate) fn plan_view(
        &mut self,
        plan: &Plan,
        outdated: bool,
    ) -> Result<PlanView, ProjectError> {
        let room = self.project.room;
        let mut lays = Vec::new();
        for lay in &plan.lays {
            let marker = self.marker_for(&lay.ratio).ok_or(ProjectError::Unknown)?;
            // The markers of an old plan may contradict the new patterns, for
            // example because a size is gone. They are replaced anyway.
            let judged = match self.editor(number(marker)) {
                Ok((_, editor)) => Some((editor.spec.clone(), editor.violations.len())),
                Err(ProjectError::Nest(_)) if outdated => None,
                Err(error) => return Err(error),
            };
            let entry = &self.project.markers[marker];
            let (layout, exported) = (&entry.marker, entry.exported);
            let plies: u32 = lay.plies.values().sum();
            let per_ply = layout.length + room.end_loss;
            lays.push(LayView {
                marker: number(marker),
                ratio: size_counts(&self.project, &lay.ratio),
                plies: lay
                    .plies
                    .iter()
                    .map(|(colour, plies)| ColourPlies {
                        colour: colour.clone(),
                        plies: *plies,
                    })
                    .collect(),
                length: layout.length.to_mm(),
                too_long: layout.length > room.max_length,
                efficiency: judged
                    .as_ref()
                    .map_or(0.0, |(spec, _)| efficiency(spec, layout) * 100.0),
                violations: judged.map_or(0, |(_, count)| number(count)),
                cloth: per_ply.to_mm() * f64::from(plies),
                exported,
            });
        }
        let plies = |lay: &LayView| lay.plies.iter().map(|p| p.plies).sum::<u32>();
        let total = lays.iter().map(plies).sum::<u32>();
        Ok(PlanView {
            cloth: lays.iter().map(|lay| lay.cloth).sum(),
            end_loss: room.end_loss.to_mm() * f64::from(total),
            plies: total,
            highest: lays.iter().map(plies).max().unwrap_or(0),
            garments: quantities(&plan.garments),
            lays,
        })
    }

    /// A marker.
    ///
    /// # Errors
    ///
    /// Fails if there is no such marker.
    pub fn marker(&mut self, marker: u32) -> Result<MarkerView, ProjectError> {
        let (index, editor) = self.editor(marker)?;
        let violations = editor.violations.iter().map(ViolationView::from).collect();
        let (can_undo, can_redo) = (editor.can_undo(), editor.can_redo());
        let spec = &self.editors[&index].spec;
        let entry = &self.project.markers[index];
        Ok(MarkerView {
            marker,
            ratio: size_counts(&self.project, &entry.ratio),
            length: entry.marker.length.to_mm(),
            width: spec.fabric().usable_width.to_mm(),
            efficiency: efficiency(spec, &entry.marker) * 100.0,
            placements: placements(spec, &entry.marker, &entry.locked),
            violations,
            can_undo,
            can_redo,
            run: entry.run.as_ref().map(|run| RunView {
                seed: run.seed.to_string(),
                reproducible: run.moves.is_some(),
                seconds: run.spent_ms as f64 / 1_000.0,
            }),
        })
    }

    /// The shapes on a marker, enlarged by the shrinkage.
    ///
    /// # Errors
    ///
    /// Fails if there is no such marker.
    pub fn shapes(&mut self, marker: u32) -> Result<MarkerShapes, ProjectError> {
        let (_, editor) = self.editor(marker)?;
        let spec = editor.spec.clone();
        let mut pieces = Vec::new();
        for (id, piece) in spec.pieces().iter().filter(|(_, p)| !p.copies.is_empty()) {
            let StylePiece { pattern, .. } = &self.piece(id.0)?.piece;
            let pattern = pattern.clone();
            let enlarged = self.project.fabric.shrinkage.enlarge(&pattern)?;
            let turns = piece.orientation.quarter_turns;
            pieces.push(MarkerPiece {
                piece: id.0,
                name: enlarged.name.clone(),
                size: enlarged.size.clone(),
                shape: (&enlarged).into(),
                directions: [0.0, 90.0, 180.0, 270.0]
                    .into_iter()
                    .zip(turns)
                    .filter_map(|(degrees, allowed)| allowed.then_some(degrees))
                    .collect(),
                max_tilt: f64::from(piece.orientation.max_tilt) / 1_000.0,
                reference: piece.stripe.map(|rule| point(rule.reference)),
            });
        }
        Ok(MarkerShapes { pieces })
    }

    /// Checks a marker again from the beginning and measures it.
    ///
    /// # Errors
    ///
    /// Fails if there is no such marker.
    pub fn check(&mut self, marker: u32) -> Result<CheckView, ProjectError> {
        let (index, editor) = self.editor(marker)?;
        let spec = editor.spec.clone();
        let marker = &self.project.markers[index].marker;
        let violations = validate(&spec, marker.clone()).err().unwrap_or_default();
        let mut lower = spec.fabric().usable_width;
        let mut upper = Um::ZERO;
        let mut largest_tilt = 0;
        for p in &marker.placements {
            let Some(piece) = spec.pieces().get(&p.piece) else {
                continue;
            };
            let bounds = p.pose.apply_to(&piece.outline)?.bounds();
            lower = lower.min(bounds.min.y);
            upper = upper.max(bounds.max.y);
            let quarter = p.pose.rotation.nearest_quarter();
            largest_tilt = largest_tilt.max(p.pose.rotation.distance(quarter));
        }
        let Rules { min_gap, .. } = spec.rules();
        let patterned = spec.fabric().repeat_x.is_some() || spec.fabric().repeat_y.is_some();
        let needed = |matched: bool| {
            let pieces = spec.pieces().values();
            let pieces = pieces.filter(|p| !matched || p.stripe.is_some());
            number(pieces.map(|p| p.copies.len()).sum())
        };
        Ok(CheckView {
            violations: violations.iter().map(ViolationView::from).collect(),
            needed: needed(false),
            placed: number(marker.placements.len()),
            margin_lower: lower.to_mm(),
            margin_upper: (spec.fabric().usable_width - upper).to_mm(),
            smallest_gap: smallest_gap(&spec, marker, MEASURED_GAP).map(Um::to_mm),
            required_gap: min_gap.to_mm(),
            largest_tilt: f64::from(largest_tilt) / 1_000.0,
            matched: if patterned { needed(true) } else { 0 },
            flaws: number(spec.fabric().flaws.len()),
        })
    }
}

/// Puts what was read into the project.
pub(crate) fn take_patterns(project: &mut Project, patterns: Patterns) {
    project.source = patterns.source;
    project.pieces = patterns.pieces;
    project.notes = patterns.notes;
    project.left_out = patterns.left_out;
}

/// The entry of the list on the first screen.
pub(crate) fn card(id: &str, overview: Overview) -> OrderCard {
    let Overview {
        project,
        saved_at,
        interrupted,
    } = overview;
    let mut card = OrderCard {
        id: id.to_owned(),
        name: project.name.clone(),
        file_name: project.source.file_name.clone(),
        garments: project.order.iter().map(|line| line.quantity).sum(),
        stage: None,
        open_questions: number(project.open_questions()),
        violations: 0,
        placed: 0,
        exported: false,
        saved_at,
        interrupted,
        problem: None,
    };
    card.stage = Some(match &project.plans {
        _ if card.open_questions > 0 => Stage::Patterns,
        _ if project.order.is_empty() => Stage::Cloth,
        Some(set) if !set.outdated => {
            let pieces = project.style_pieces();
            card.exported = true;
            for marker in &project.markers {
                let mut lays = set.planned.plans.get(set.chosen).into_iter();
                let used = |plan: &Plan| plan.lays.iter().any(|lay| lay.ratio == marker.ratio);
                if !lays.any(used) {
                    continue;
                }
                card.exported &= marker.exported;
                card.placed += number(marker.marker.placements.len());
                card.violations += match project.marker_order(&pieces, &marker.ratio).spec() {
                    Ok(spec) => validate(&spec, marker.marker.clone())
                        .err()
                        .map_or(0, |violations| number(violations.len())),
                    Err(_) => 1,
                };
            }
            if card.violations > 0 {
                Stage::Marker
            } else {
                Stage::Ready
            }
        }
        _ => Stage::Plan,
    });
    card
}

fn text(field: &'static str, value: &str) -> Result<String, ProjectError> {
    let value = value.trim();
    if value.is_empty() || value.chars().count() > MAX_NAME {
        return Err(ProjectError::Input {
            field,
            min: 1.0,
            max: MAX_NAME as f64,
        });
    }
    Ok(value.to_owned())
}

fn read_cloth(cloth: &Cloth) -> Result<(Fabric, pastal_model::Spreading, Um), ProjectError> {
    let repeat = |field, repeat: Option<f64>| {
        repeat
            .map(|repeat| length(field, repeat, 2.0, 2_000.0))
            .transpose()
    };
    let width = length("width", cloth.width, 100.0, 5_000.0)?;
    let selvedge = length("selvedge", cloth.selvedge, 0.0, cloth.width * 0.4)?;
    if cloth.flaws.len() > MAX_FLAWS {
        return Err(ProjectError::Input {
            field: "flaws",
            min: 0.0,
            max: MAX_FLAWS as f64,
        });
    }
    let flaws = cloth.flaws.iter().map(|area| {
        let start = Point {
            x: from_mm("x", area.x)?,
            y: from_mm("y", area.y)?,
        };
        let end = Point {
            x: start.x + length("length", area.length, 1.0, 50_000.0)?,
            y: start.y + length("width", area.width, 1.0, 5_000.0)?,
        };
        Ok(Flaw {
            outline: Outline::rectangle(start, end)?,
            quality: FLAWED,
        })
    });
    let fabric = Fabric {
        form: cloth.form.into(),
        width,
        selvedge,
        nap: cloth.nap.into(),
        shrinkage: Shrinkage {
            length: percent("shrinkage_length", cloth.shrinkage_length, 30.0)?,
            width: percent("shrinkage_width", cloth.shrinkage_width, 30.0)?,
        },
        repeat_x: repeat("repeat_x", cloth.repeat_x)?,
        repeat_y: repeat("repeat_y", cloth.repeat_y)?,
        flaws: flaws.collect::<Result<_, ProjectError>>()?,
    };
    let min_gap = length("min_gap", cloth.min_gap, 0.0, 50.0)?;
    Ok((fabric, cloth.spreading.into(), min_gap))
}

fn cloth_view(project: &Project) -> Cloth {
    let fabric = &project.fabric;
    Cloth {
        form: fabric.form.into(),
        width: fabric.width.to_mm(),
        selvedge: fabric.selvedge.to_mm(),
        nap: fabric.nap.into(),
        repeat_x: fabric.repeat_x.map(Um::to_mm),
        repeat_y: fabric.repeat_y.map(Um::to_mm),
        shrinkage_length: f64::from(fabric.shrinkage.length) / 100.0,
        shrinkage_width: f64::from(fabric.shrinkage.width) / 100.0,
        spreading: project.spreading.into(),
        min_gap: project.min_gap.to_mm(),
        flaws: fabric
            .flaws
            .iter()
            .map(|flaw| {
                let bounds = flaw.outline.bounds();
                FlawArea {
                    x: bounds.min.x.to_mm(),
                    y: bounds.min.y.to_mm(),
                    length: bounds.length().to_mm(),
                    width: bounds.width().to_mm(),
                }
            })
            .collect(),
    }
}

fn room_view(room: &CuttingRoom) -> Room {
    Room {
        max_plies: room.max_plies,
        max_length: room.max_length.to_mm(),
        max_garments: room.max_garments,
        under: f64::from(room.under) / 100.0,
        over: f64::from(room.over) / 100.0,
        end_loss: room.end_loss.to_mm(),
        lay_cost: room.lay_cost.to_mm(),
    }
}

fn piece_view(entry: &ProjectPiece) -> PieceView {
    let pattern = &entry.piece.pattern;
    let rules = entry.piece.rules;
    let bounds = pattern.outline.bounds();
    let question = |(number, (question, answer)): (u32, (Question, Option<Answer>))| {
        let (at, gap) = match question {
            Question::Gap { at, gap } => (Some(point(at)), Some(gap.to_mm())),
            _ => (None, None),
        };
        QuestionView {
            number,
            kind: question.into(),
            at,
            gap,
            answer: answer.map(Into::into),
        }
    };
    let open = entry.open.iter().map(|q| (*q, None));
    let answered = entry.answered.iter().map(|(q, a)| (*q, Some(*a)));
    PieceView {
        name: pattern.name.clone(),
        size: pattern.size.clone(),
        material: pattern.material.clone(),
        as_drawn: pattern.quantity.as_drawn,
        mirrored: pattern.quantity.mirrored,
        included: entry.included,
        length: bounds.length().to_mm(),
        width: bounds.width().to_mm(),
        rules: RulesView {
            any_quarter_turn: rules.any_quarter_turn,
            max_tilt: f64::from(rules.max_tilt) / 1_000.0,
            matched: rules.stripe.is_some(),
            accepts_flaws: rules.min_quality == FLAWED,
        },
        open: (0..).zip(open).map(question).collect(),
        answered: (0..).zip(answered).map(question).collect(),
    }
}

fn quantities(lines: &[OrderLine]) -> Vec<Quantities> {
    lines
        .iter()
        .map(|line| Quantities {
            size: line.size.clone(),
            colour: line.colour.clone(),
            quantity: line.quantity,
        })
        .collect()
}

/// The ratio in the order of the sizes in the pattern file.
fn size_counts(project: &Project, ratio: &Ratio) -> Vec<SizeCount> {
    let sizes = project.sizes();
    let mut counts: Vec<SizeCount> = ratio
        .iter()
        .filter(|(_, count)| **count > 0)
        .map(|(size, count)| SizeCount {
            size: size.clone(),
            count: *count,
        })
        .collect();
    counts.sort_by_key(|c| sizes.iter().position(|size| *size == c.size));
    counts
}
