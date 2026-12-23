import {
  clamp,
  readable,
  visible,
  type Camera,
  type Frame
} from './camera';
import { drawCloth, drawFrame, drawSaving } from './drawCloth';
import { drawItems } from './drawPieces';
import type { Look } from './look';
import { clear, clearRuler, FONTS, type Pen } from './pen';
import { itemsIn, type Item, type Scene } from './scene';

/** What lies above the fixed pieces and changes while a piece is moved. */
export interface Overlay {
  readonly selected: Item | null;
  /** Pieces that take part in a violation right now. */
  readonly violated: ReadonlySet<number>;
  /** Pieces that are only wrong because of the chosen one. */
  readonly partners: ReadonlySet<number>;
  /** The current end of the marker. */
  readonly length: number;
}

/** The part of the cloth that a search has saved. */
export interface Saving {
  readonly from: number;
  readonly to: number;
  readonly text: string;
}

/**
 * Draws a marker on two layers: the pieces that lie still, and above them the
 * chosen one. Nothing runs unless something was changed.
 */
export class Painter {
  private readonly layers: readonly [CanvasRenderingContext2D, CanvasRenderingContext2D];
  private scene: Scene | null = null;
  private overlay: Overlay | null = null;
  private saving: Saving | null = null;
  private size = { width: 1, height: 1 };
  private view: Camera | null = null;
  private frame = 0;
  private readonly dirty = { below: true, above: true };
  private stopped = false;

  constructor(
    private readonly canvases: readonly [HTMLCanvasElement, HTMLCanvasElement],
    private readonly moved: (camera: Camera, frame: Frame) => void
  ) {
    const [below, above] = canvases.map((canvas) => canvas.getContext('2d'));
    if (!below || !above) throw new Error('the canvas is not available');
    this.layers = [below, above];
    void Promise.all(FONTS.map((font) => document.fonts.load(font))).then(() => {
      this.request();
    });
  }

  stop(): void {
    this.stopped = true;
    cancelAnimationFrame(this.frame);
  }

  resize(width: number, height: number): void {
    if (width < 1 || height < 1) return;
    const fits = this.view !== null && this.isWhole();
    this.size = { width, height };
    if (fits) this.view = null;
    this.look(this.camera);
  }

  /** Shows another marker, or another state of the same one. */
  show(scene: Scene, saving: Saving | null = null): void {
    const first = this.scene === null;
    const whole = !first && this.isWhole();
    this.scene = scene;
    this.saving = saving;
    if (first || whole) this.view = null;
    this.look(this.camera);
  }

  select(overlay: Overlay): void {
    const other = overlay.selected?.index !== this.overlay?.selected?.index;
    const violated = this.overlay?.violated !== overlay.violated || this.overlay.partners !== overlay.partners;
    this.overlay = overlay;
    this.request(other || violated, true);
  }

  look(camera: Camera): void {
    this.view = clamp(camera, this.area);
    this.moved(this.view, this.area);
    this.request();
  }

  get area(): Frame {
    const end = Math.max(this.scene?.length ?? 1, this.saving?.to ?? 0, this.overlay?.length ?? 0);
    // Some cloth behind the end, so that a piece can be moved there.
    return { ...this.size, length: Math.max(1, end * 1.02), across: this.scene?.width ?? 1 };
  }

  get camera(): Camera {
    return this.view ?? readable(this.area);
  }

  private isWhole(): boolean {
    const camera = this.camera;
    const { left, right } = visible(camera, this.area);
    return left <= 0 && right >= (this.scene?.length ?? 0);
  }

  private request(below = true, above = true): void {
    this.dirty.below ||= below;
    this.dirty.above ||= above;
    if (this.frame !== 0 || this.stopped) return;
    this.frame = requestAnimationFrame(() => {
      this.frame = 0;
      this.paint();
    });
  }

  private pen(layer: 0 | 1): Pen {
    const canvas = this.canvases[layer];
    const ratio = window.devicePixelRatio;
    const width = Math.round(this.size.width * ratio);
    const height = Math.round(this.size.height * ratio);
    if (canvas.width !== width) canvas.width = width;
    if (canvas.height !== height) canvas.height = height;
    const { camera, area } = this;
    // The cloth goes on behind the end of a short marker.
    const length = Math.max(area.length, area.width / camera.scale);
    return { context: this.layers[layer], camera, frame: { ...area, length }, ratio };
  }

  private paint(): void {
    const { scene, overlay } = this;
    if (!scene) return;
    const patterned = scene.repeatX !== null || scene.repeatY !== null;
    const selected = overlay?.selected ?? null;
    const violated = overlay?.violated ?? scene.violated;
    const lookOf = (item: Item): Look => ({
      violated: violated.has(item.index),
      partner: overlay?.partners.has(item.index) ?? false,
      selected: item.index === selected?.index,
      patterned
    });
    if (this.dirty.below) {
      const pen = this.pen(0);
      const items = itemsIn(scene, visible(pen.camera, pen.frame));
      drawCloth(pen, scene);
      drawItems(pen, items.filter((item) => item.index !== selected?.index), lookOf);
      const { saving } = this;
      if (saving) drawSaving(pen, saving.from, saving.to, scene.width, saving.text);
      clearRuler(pen, scene);
    }
    if (this.dirty.above || this.dirty.below) {
      const pen = this.pen(1);
      clear(pen);
      if (selected) drawItems(pen, [selected], lookOf);
      clearRuler(pen, scene);
      drawFrame(pen, scene, overlay?.length ?? scene.length);
    }
    this.dirty.below = false;
    this.dirty.above = false;
  }
}
