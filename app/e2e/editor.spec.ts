import type { Page } from '@playwright/test';
import { expect, test } from './app';

const picker = (page: Page) => page.getByRole('combobox', { name: 'Parça seç' });

test.beforeEach(async ({ app, page }) => {
  await app.makeMarker({ M: 4 });
  await page.getByRole('button', { name: 'Elle düzelt' }).click();
  await expect(picker(page)).toBeVisible();
});

test('the keyboard chooses, moves, turns and locks a piece', async ({ app, page }) => {
  const canvas = page.getByRole('application');
  const piece = async () => (await app.marker()).placements[0];
  const start = await piece();
  if (!start) throw new Error('the marker is empty');

  await canvas.focus();
  await canvas.press('Enter');
  await expect(picker(page)).toHaveValue('0');
  await canvas.press('ArrowRight');
  await expect.poll(async () => ((await piece())?.x ?? 0) - start.x).toBeCloseTo(1, 3);
  await canvas.press('Shift+ArrowUp');
  await expect.poll(async () => ((await piece())?.y ?? 0) - start.y).toBeCloseTo(0.1, 3);

  await canvas.press('Control+z');
  await expect.poll(async () => ((await piece())?.y ?? 0) - start.y).toBeCloseTo(0, 3);
  await canvas.press('Control+y');
  await expect.poll(async () => ((await piece())?.y ?? 0) - start.y).toBeCloseTo(0.1, 3);
  await canvas.press('Control+z');
  await canvas.press('Control+z');
  await expect.poll(piece).toEqual(start);
  await expect(page.getByRole('button', { name: 'Geri al' })).toBeDisabled();

  await canvas.press('r');
  await expect
    .poll(async () => Math.abs(((await piece())?.degrees ?? 0) - start.degrees))
    .toBeCloseTo(180, 3);
  await canvas.press('Control+z');
  await expect.poll(async () => (await piece())?.degrees).toBeCloseTo(start.degrees, 3);

  await canvas.press('l');
  await expect(page.getByRole('button', { name: 'Kilidi aç' })).toBeVisible();
  const locked = await piece();
  await canvas.press('ArrowRight');
  await expect(page.getByRole('alert')).toHaveText('Bu parça kilitli. Önce kilidini aç.');
  expect(await piece()).toEqual(locked);
  await canvas.press('l');
  await expect(page.getByRole('button', { name: 'Kilitle' })).toBeVisible();

  await canvas.press('Tab');
  await expect(picker(page)).toHaveValue('1');
  await canvas.press('Shift+Tab');
  await expect(picker(page)).toHaveValue('0');
  await canvas.press('Escape');
  await expect(picker(page)).toHaveValue('-1');
  await canvas.press('Tab');
  await expect(canvas).not.toBeFocused();
});

test('sliding stops at the neighbour with the gap kept', async ({ app, page }) => {
  const canvas = page.getByRole('application');
  await canvas.focus();
  await canvas.press('End');
  await canvas.press('Shift+ArrowRight');
  await canvas.press('Control+ArrowLeft');
  await expect(page.getByRole('button', { name: 'Yinele' })).toBeDisabled();
  await expect(page.getByRole('heading', { name: 'İhlal yok' })).toBeVisible();
  const last = (await app.marker()).placements.length - 1;
  await canvas.press('Control+ArrowRight');
  await expect(picker(page)).toHaveValue(String(last));
});

test('a dragged piece shows what is wrong before it is dropped', async ({ app, page }) => {
  const canvas = page.getByRole('application');
  const box = await canvas.boundingBox();
  if (!box) throw new Error('the drawing is not visible');
  const at = { x: box.x + 90, y: box.y + box.height * 0.7 };
  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  const index = Number(await picker(page).inputValue());
  expect(index).toBeGreaterThanOrEqual(0);
  const before = (await app.marker()).placements[index];

  await page.mouse.move(at.x, box.y + box.height + 60, { steps: 40 });
  const violation = page.getByRole('heading', { name: /ihlal: kumaştan taşıyor$/ });
  await expect(violation).toBeVisible();
  await expect(page.getByText('alt kenardan taştı')).toBeVisible();
  // Nothing was changed yet.
  expect((await app.marker()).placements[index]).toEqual(before);
  const probes = await page.evaluate(() => ({
    sent: window.pastalTest.calls['probe_placement'],
    atOnce: window.pastalTest.parallel['probe_placement']
  }));
  expect(probes.atOnce).toBe(1);
  expect(probes.sent).toBeGreaterThan(1);

  await page.keyboard.press('Escape');
  await expect(violation).toBeHidden();
  await page.mouse.up();
  expect((await app.marker()).placements[index]).toEqual(before);

  await page.mouse.move(at.x, at.y);
  await page.mouse.down();
  await page.mouse.move(at.x, box.y + box.height + 60, { steps: 10 });
  await page.mouse.up();
  await expect.poll(async () => (await app.marker()).violations.length).toBeGreaterThan(0);
  await expect(app.tab('Pastal')).toContainText('ihlal');
  await page.getByRole('button', { name: 'Eski yerine koy' }).click();
  await expect(page.getByRole('heading', { name: 'İhlal yok' })).toBeVisible();
  await page.getByRole('button', { name: 'Düzeltmeyi bitir' }).click();
  await expect(page.getByRole('heading', { name: '6 kural denetlendi, 6’sı sağlanıyor' })).toBeVisible();
});

test('a tilted piece is named and laid straight again', async ({ app, page }) => {
  await picker(page).selectOption({ index: 1 });
  const angle = page.getByRole('textbox', { name: /^Açı/ });
  const straight = (await app.marker()).placements[0]?.degrees ?? 0;
  await angle.fill(String(straight + 5));
  await angle.press('Enter');
  await expect(page.getByRole('heading', { name: /ihlal: düz boy iplik$/ })).toBeVisible();
  await expect(page.getByText('eğik, sınır 0°')).toBeVisible();
  // Enter counts once.
  expect(await page.evaluate(() => window.pastalTest.calls['apply_edit'])).toBe(1);

  await page.getByRole('button', { name: /’ye döndür$/ }).click();
  await expect(page.getByText('eğik, sınır 0°')).toBeHidden();
  await expect.poll(async () => (await app.marker()).placements[0]?.degrees).toBeCloseTo(straight, 3);
});

test('the view can be zoomed and moved without choosing a piece', async ({ page }) => {
  const canvas = page.getByRole('application');
  const slider = page.getByRole('slider', { name: 'Pastal boyunca kaydır' });
  await expect(slider).toHaveCount(0);
  await canvas.focus();
  for (let i = 0; i < 4; i++) await canvas.press('+');
  await expect(slider).toBeVisible();
  const from = await slider.inputValue();
  await canvas.press('PageDown');
  await expect(slider).not.toHaveValue(from);
  await canvas.press('f');
  await expect(slider).toHaveCount(0);
  await canvas.hover();
  await page.mouse.wheel(0, -600);
  await expect(slider).toBeVisible();
});
