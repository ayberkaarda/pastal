import { expect, SHIRT, test } from './app';

const FRAMES = 180;
const BUDGET = 1000 / 60;

interface Sample {
  /** Milliseconds between the frames. */
  readonly gaps: number[];
  /** Milliseconds in the callbacks of the frames, which do the drawing. */
  readonly drawing: number[];
  /** Frames in which pieces were painted. */
  readonly painted: number;
  /** The outlines that were painted in all of them. */
  readonly outlines: number;
}

declare global {
  interface Window {
    /** Time spent in animation callbacks since the last frame of the test. */
    drawTime: number;
    /** Outlines that were filled since then. */
    fills: number;
  }
}

const sorted = (values: readonly number[]) => [...values].sort((a, b) => a - b);
const at = (values: readonly number[], share: number) =>
  sorted(values)[Math.min(values.length - 1, Math.floor(values.length * share))] ?? 0;
const text = (values: readonly number[]) =>
  `median ${at(values, 0.5).toFixed(1)} ms, 95 % ${at(values, 0.95).toFixed(1)} ms, most ${at(values, 1).toFixed(1)} ms`;

test('dragging and panning with 400 pieces', async ({ app, page }) => {
  test.setTimeout(300_000);
  await page.addInitScript(() => {
    window.drawTime = 0;
    window.fills = 0;
    const { prototype } = CanvasRenderingContext2D;
    const fill = Reflect.get(prototype, 'fill') as (...args: unknown[]) => void;
    prototype.fill = function (this: CanvasRenderingContext2D, ...args: unknown[]): void {
      window.fills += 1;
      Reflect.apply(fill, this, args);
    };
    const request = window.requestAnimationFrame.bind(window);
    window.requestAnimationFrame = (callback) =>
      request((time) => {
        const start = performance.now();
        callback(time);
        window.drawTime += performance.now() - start;
      });
  });

  await app.start();
  await app.import(SHIRT);
  await app.tab('Kesim planı').click();
  const type = async (label: string | RegExp, value: string) => {
    await page.getByLabel(label).fill(value);
    await page.getByLabel(label).press('Tab');
  };
  await type('Renk 1, M beden, istenen adet', '25');
  await type(/^En çok kat/, '1');
  await type(/^En uzun pastal/, '45');
  await type(/^Pastalda en çok giysi/, '25');
  await page.getByRole('button', { name: 'Planı hesapla' }).click();
  await expect(page.getByRole('button', { name: 'Bu planla pastala geç' })).toBeVisible({ timeout: 240_000 });
  await page.getByRole('button', { name: 'Bu planla pastala geç' }).click();
  expect((await app.marker()).placements).toHaveLength(400);
  await page.getByRole('button', { name: 'Elle düzelt' }).click();

  const canvas = page.getByRole('application');
  const box = await canvas.boundingBox();
  if (!box) throw new Error('the drawing is not visible');
  const session = await page.context().newCDPSession(page);
  await session.send('Performance.enable');
  const busy = async (): Promise<{ script: number; task: number }> => {
    const { metrics } = await session.send('Performance.getMetrics');
    const value = (name: string) => (metrics.find((metric) => metric.name === name)?.value ?? 0) * 1000;
    return { script: value('ScriptDuration'), task: value('TaskDuration') };
  };

  /** One pointer event per frame, as a pointer on a display with 60 Hz sends them. */
  const measure = async (name: string): Promise<void> => {
    const before = await busy();
    const { gaps, drawing, painted, outlines } = await canvas.evaluate(
      (stage, frames) =>
        new Promise<Sample>((resolve) => {
          const area = stage.getBoundingClientRect();
          const gaps: number[] = [];
          const drawing: number[] = [];
          let painted = 0;
          let outlines = 0;
          let last = 0;
          let count = 0;
          const step = (time: number): void => {
            if (last > 0) {
              gaps.push(time - last);
              drawing.push(window.drawTime);
              painted += window.fills > 0 ? 1 : 0;
              outlines += window.fills;
            }
            window.drawTime = 0;
            window.fills = 0;
            last = time;
            if (count++ === frames) {
              resolve({ gaps, drawing, painted, outlines });
              return;
            }
            const turn = (count / frames) * Math.PI * 4;
            stage.dispatchEvent(
              new PointerEvent('pointermove', {
                clientX: area.left + area.width * (0.5 + 0.3 * Math.sin(turn)),
                clientY: area.top + area.height * (0.5 + 0.3 * Math.cos(turn)),
                bubbles: true
              })
            );
            requestAnimationFrame(step);
          };
          requestAnimationFrame(step);
        }),
      FRAMES
    );
    const after = await busy();
    const script = (after.script - before.script) / FRAMES;
    const task = (after.task - before.task) / FRAMES;
    console.log(
      `${name}: frame ${text(gaps)}; drawing calls ${text(drawing)}; ` +
        `script ${script.toFixed(1)} ms and main thread ${task.toFixed(1)} ms per frame; ` +
        `painted in ${painted} of ${FRAMES} frames, ${Math.round(outlines / Math.max(1, painted))} fills each`
    );
    // Otherwise nothing would have moved, and the numbers would mean nothing.
    expect(painted, `${name}: frames`).toBeGreaterThan(FRAMES * 0.8);
    expect(at(drawing, 0.95), `${name}: drawing`).toBeLessThan(BUDGET);
    expect(script, `${name}: script`).toBeLessThan(BUDGET);
  };

  const middle = { x: box.x + box.width / 2, y: box.y + box.height / 2 };
  await page.mouse.move(middle.x, middle.y);
  await page.mouse.down();
  await expect(page.getByRole('combobox', { name: 'Parça seç' })).not.toHaveValue('-1');
  await measure('dragging a piece, 400 on the marker');
  await page.keyboard.press('Escape');
  await page.mouse.up();

  await canvas.press('f');
  await page.mouse.move(middle.x, middle.y);
  await page.mouse.down();
  await measure('dragging with the whole marker in view');
  await page.keyboard.press('Escape');
  await page.mouse.up();

  await canvas.press('f');
  await page.mouse.move(middle.x, box.y + 8);
  await page.mouse.down();
  await measure('panning');
  await page.mouse.up();

  // Nearly all pieces in view is the most work, because none can be left out.
  await canvas.press('f');
  await canvas.press('+');
  await page.mouse.move(middle.x, box.y + 8);
  await page.mouse.down();
  await measure('panning with nearly all pieces in view');
  await page.mouse.up();

  /** What the drawing calls cost including the pixels, by reading one pixel back. */
  const pixels = await canvas.evaluate(async (stage) => {
    const layers = [...stage.querySelectorAll('canvas')].map((layer) => layer.getContext('2d'));
    const costs: number[] = [];
    for (let i = 0; i < 30; i++) {
      window.drawTime = 0;
      stage.dispatchEvent(new WheelEvent('wheel', { deltaX: i % 2 ? -40 : 40, cancelable: true }));
      await new Promise((resolve) => requestAnimationFrame(resolve));
      const drawn = window.drawTime;
      const start = performance.now();
      for (const layer of layers) layer?.getImageData(0, 0, 1, 1);
      costs.push(drawn + performance.now() - start);
    }
    return costs;
  });
  console.log(`one frame with nearly all pieces and their pixels: ${text(pixels)}`);
  expect(at(pixels, 0.95)).toBeLessThan(BUDGET);

  // Nothing is drawn when nothing changes.
  const idle = await page.evaluate(async () => {
    window.drawTime = 0;
    await new Promise((resolve) => setTimeout(resolve, 500));
    return window.drawTime;
  });
  expect(idle).toBe(0);
});
