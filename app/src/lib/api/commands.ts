import { invoke } from '@tauri-apps/api/core';
import type { CheckpointView } from '#lib/bindings/CheckpointView.js';
import type { CheckView } from '#lib/bindings/CheckView.js';
import type { Cloth } from '#lib/bindings/Cloth.js';
import type { Edit } from '#lib/bindings/Edit.js';
import type { ImportResult } from '#lib/bindings/ImportResult.js';
import type { LayerUseName } from '#lib/bindings/LayerUseName.js';
import type { MarkerShapes } from '#lib/bindings/MarkerShapes.js';
import type { MarkerView } from '#lib/bindings/MarkerView.js';
import type { OrderCard } from '#lib/bindings/OrderCard.js';
import type { OrderView } from '#lib/bindings/OrderView.js';
import type { OutputFormat } from '#lib/bindings/OutputFormat.js';
import type { OutputView } from '#lib/bindings/OutputView.js';
import type { PageImage } from '#lib/bindings/PageImage.js';
import type { PieceAnswer } from '#lib/bindings/PieceAnswer.js';
import type { Quantities } from '#lib/bindings/Quantities.js';
import type { QuestionKind } from '#lib/bindings/QuestionKind.js';
import type { ReportFormat } from '#lib/bindings/ReportFormat.js';
import type { ReportText } from '#lib/bindings/ReportText.js';
import type { ReportView } from '#lib/bindings/ReportView.js';
import type { Room } from '#lib/bindings/Room.js';
import type { RulesView } from '#lib/bindings/RulesView.js';
import type { SavedFile } from '#lib/bindings/SavedFile.js';
import type { ShapeView } from '#lib/bindings/ShapeView.js';
import type { SheetTexts } from '#lib/bindings/SheetTexts.js';
import type { UnitName } from '#lib/bindings/UnitName.js';
import type { ViolationView } from '#lib/bindings/ViolationView.js';
import { toFailure } from './errors';

async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
  try {
    return await invoke<T>(command, args);
  } catch (reason) {
    throw toFailure(reason);
  }
}

/** Where a piece would lie. */
export interface Probe {
  readonly placement: number;
  readonly x: number;
  readonly y: number;
  readonly degrees: number;
}

/** The commands of the app. Every one can throw a `CommandFailure`. */
export const commands = {
  listOrders: () => call<OrderCard[]>('list_orders'),
  openOrder: (id: string) => call<OrderView>('open_order', { id }),
  closeOrder: () => call<null>('close_order'),
  saveProject: () => call<null>('save_project'),
  getDrawings: () => call<ShapeView[]>('get_drawings'),
  listCheckpoints: () => call<CheckpointView[]>('list_checkpoints'),
  restoreCheckpoint: (id: number) => call<OrderView>('restore_checkpoint', { id }),
  importDxf: () => call<ImportResult>('import_dxf'),
  importDropped: () => call<ImportResult>('import_dropped'),
  confirmImport: (unit: UnitName) => call<ImportResult>('confirm_import', { unit }),
  renameOrder: (name: string) => call<OrderView>('rename_order', { name }),
  setUnit: (unit: UnitName) => call<OrderView>('set_unit', { unit }),
  setLayer: (name: string, decision: LayerUseName) =>
    call<OrderView>('set_layer', { name, decision }),
  answerQuestion: (pieces: readonly number[], question: QuestionKind, answer: PieceAnswer) =>
    call<OrderView>('answer_question', { pieces, question, answer }),
  takeAnswerBack: (pieces: readonly number[], question: QuestionKind) =>
    call<OrderView>('take_answer_back', { pieces, question }),
  setIncluded: (pieces: readonly number[], included: boolean) =>
    call<OrderView>('set_included', { pieces, included }),
  setRules: (pieces: readonly number[], rules: RulesView) =>
    call<OrderView>('set_rules', { pieces, rules }),
  setCloth: (cloth: Cloth) => call<OrderView>('set_cloth', { cloth }),
  setQuantities: (lines: readonly Quantities[]) => call<OrderView>('set_quantities', { lines }),
  setRoom: (room: Room) => call<OrderView>('set_room', { room }),
  planCut: () => call<null>('plan_cut'),
  choosePlan: (plan: number) => call<OrderView>('choose_plan', { plan }),
  getOrder: () => call<OrderView>('get_order'),
  getMarker: (marker: number) => call<MarkerView>('get_marker', { marker }),
  getMarkerShapes: (marker: number) => call<MarkerShapes>('get_marker_shapes', { marker }),
  startNesting: (marker: number, seconds: number) =>
    call<null>('start_nesting', { marker, seconds }),
  cancelNesting: () => call<null>('cancel_nesting'),
  applyEdit: (marker: number, edit: Edit) => call<MarkerView>('apply_edit', { marker, edit }),
  probePlacement: (marker: number, probe: Probe) =>
    call<ViolationView[]>('probe_placement', { marker, ...probe }),
  validateMarker: (marker: number) => call<CheckView>('validate_marker', { marker }),
  prepareOutput: (marker: number, format: OutputFormat, texts: SheetTexts) =>
    call<OutputView>('prepare_output', { marker, format, texts }),
  getOutputPage: (page: number, scale: number) =>
    call<PageImage>('get_output_page', { page, scale }),
  exportMarker: (name: string) => call<SavedFile | null>('export_marker', { name }),
  getReport: () => call<ReportView>('get_report'),
  exportReport: (name: string, report: ReportText, format: ReportFormat) =>
    call<SavedFile | null>('export_report', { name, report, format })
} as const;
