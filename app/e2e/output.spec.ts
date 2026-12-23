import type { Page } from '@playwright/test';
import type { MarkerView } from '../src/lib/bindings/MarkerView.js';
import type { OutputView } from '../src/lib/bindings/OutputView.js';
import { expect, test, type App } from './app';

const SAVE_PDF = { name: 'PDF olarak kaydet' };
const SAVE_PLOT = { name: 'Plotter dosyasını kaydet' };

const paper = (page: Page, name: string) => page.getByRole('radio', { name: new RegExp(`^${name}`) });

/** The number of the page that is shown, once its picture was drawn. */
async function expectPage(page: Page, number: number): Promise<void> {
  const canvas = page.locator('canvas[data-page]');
  await expect(canvas).toHaveAttribute('data-page', String(number));
  const inked = await canvas.evaluate((element: HTMLCanvasElement) => {
    const pixels = element.getContext('2d')?.getImageData(0, 0, element.width, element.height).data;
    return pixels?.some((value, i) => i % 4 === 0 && value < 200) ?? false;
  });
  expect(inked, `page ${number} is not empty`).toBe(true);
}

async function sheetsOnCard(page: Page, name: string): Promise<number> {
  const card = page.locator('label', { has: paper(page, name) });
  await expect(card).toContainText(/\d+ sayfa/);
  return Number(/(\d+) sayfa/.exec(await card.innerText())?.[1]);
}

/** Moves one piece beside the page, so that the marker stays valid. */
async function changeMarker(app: App): Promise<MarkerView> {
  const { placements } = await app.marker();
  for (const placement of placements.keys()) {
    const edit = { kind: 'nudge', placement, dx: 30, dy: 0 };
    const marker = await app.command<MarkerView>('apply_edit', { marker: 0, edit });
    if (marker.violations.length === 0) return marker;
    await app.command('apply_edit', { marker: 0, edit: { kind: 'undo' } });
  }
  throw new Error('no piece can be moved');
}

test('the sheets of the file are shown one by one and saved as they are', async ({ app, page }) => {
  await app.openOutput();
  const a3 = await sheetsOnCard(page, 'A3 yazıcı');
  await expect(app.heading).toHaveText(`Pastal 1, ${a3} sayfaya bölünür`);
  const [, rows, columns] = /(\d+) sıra, (\d+) sütun/.exec(await page.locator('main').innerText()) ?? [];
  expect(Number(rows) * Number(columns)).toBe(a3);
  await expectPage(page, 1);

  const title = page.getByRole('heading', { level: 2, name: /sayfası$/ });
  await page.getByRole('button', { name: 'Sağında A2' }).click();
  await expect(title).toHaveText('A2 sayfası');
  await expectPage(page, 2);
  await page.getByRole('button', { name: 'Altında B2' }).click();
  await expectPage(page, 1 + Number(columns) + 2 - 1);
  await page.getByRole('application').press('ArrowLeft');
  await expect(title).toHaveText('B1 sayfası');
  await page.getByRole('application').click({ position: { x: 40, y: 40 } });
  await expect(title).toHaveText('A1 sayfası');
  // Not all sheets were asked for.
  expect(await page.evaluate(() => window.pastalTest.calls['get_output_page'])).toBeLessThan(8);

  // The amount of another paper is only known once its file was made.
  await expect(page.locator('label', { has: paper(page, 'A4 yazıcı') })).not.toContainText(/\d sayfa/);
  await paper(page, 'A4 yazıcı').check();
  expect(await sheetsOnCard(page, 'A4 yazıcı')).toBeGreaterThan(a3);
  expect(await sheetsOnCard(page, 'A3 yazıcı')).toBe(a3);

  await app.saveAs('pastal-A4.pdf');
  await page.getByRole('button', SAVE_PDF).click();
  await expect(page.getByRole('status').filter({ hasText: 'Kaydedildi: pastal-A4.pdf' })).toBeVisible();
  expect((await app.saved('pastal-A4.pdf')).subarray(0, 5).toString('latin1')).toBe('%PDF-');
  await expect(page.getByText('Çıktısı alındı')).toBeVisible();
  await expect(app.tab('Çıktı')).toContainText('1 / 1 alındı');

  // It is remembered in the list, until the marker is changed.
  await page.getByRole('button', { name: 'PASTAL, başlangıca dön' }).click();
  await expect(page.getByRole('row', { name: /GOMLEK 01/ })).toContainText('Çıktısı alındı');
  await page.getByRole('button', { name: /^GOMLEK 01/ }).click();
  await expect(app.tab('Çıktı')).toContainText('1 / 1 alındı');
  await page.getByRole('button', { name: 'Elle düzelt' }).click();
  await page.getByRole('combobox', { name: 'Parça seç' }).selectOption({ index: 1 });
  await page.getByRole('application').press('ArrowUp');
  await expect(page.getByRole('button', { name: 'Geri al' })).toBeEnabled();
  await expect(app.tab('Çıktı')).not.toContainText('alındı');
  // An undo does not bring the mark back: nobody checked what was printed.
  await page.keyboard.press('Control+z');
  await expect(app.tab('Çıktı')).toContainText('1 hazır');
});

test('a wide printer gets the marker on one sheet', async ({ app, page }) => {
  await app.openOutput();
  await paper(page, 'Geniş yazıcı').check();
  await expect(app.heading).toHaveText('Pastal 1, tek sayfaya sığar');
  await expectPage(page, 1);
  await app.saveAs('rulo.pdf');
  await page.getByRole('button', SAVE_PDF).click();
  await expect(page.getByText('Kaydedildi: rulo.pdf')).toBeVisible();
  expect((await app.saved('rulo.pdf')).subarray(0, 5).toString('latin1')).toBe('%PDF-');
});

test('a plotter file has the settings that were chosen, also next time', async ({ app, page }) => {
  await app.makeMarker();
  // Whatever is stored there must not get in the way.
  await page.evaluate(() => {
    localStorage.setItem('pastal.plotter', '{"pen":"x"');
  });
  await page.reload();
  await page.getByRole('button', { name: /^GOMLEK 01/ }).click();
  await app.tab('Çıktı').click();
  await paper(page, 'Rulo plotter').check();
  await expect(app.heading).toHaveText('Pastal 1, tek parça çizilir');
  await expect(page.getByText('Ö yerine O')).toBeVisible();
  await expect(page.getByRole('combobox', { name: 'Kalem' })).toHaveValue('1');

  await page.getByRole('combobox', { name: 'Kalem' }).selectOption('3');
  await page.getByRole('checkbox', { name: 'Hızı ben vereyim' }).check();
  const speed = page.getByRole('textbox', { name: /^Hız/ });
  await speed.fill('140');
  await speed.press('Enter');
  await expect(page.getByRole('alert')).toHaveText('1 ile 100 arasında olmalı.');
  await speed.fill('45');
  await speed.press('Enter');
  await expect(speed).toHaveAttribute('aria-invalid', 'false');
  await page.getByRole('checkbox', { name: 'Kâğıdı adım adım ilerlet' }).check();
  const step = page.getByRole('textbox', { name: /^Adım/ });
  await step.fill('80');
  await step.press('Enter');
  await expect(app.heading).toHaveText(/^Pastal 1, [2-9] adımda çizilir$/);

  await app.saveAs('pastal.plt');
  await page.getByRole('button', SAVE_PLOT).click();
  await expect(page.getByText('Kaydedildi: pastal.plt')).toBeVisible();
  const file = (await app.saved('pastal.plt')).toString('latin1');
  expect(file).toMatch(/IN;/);
  expect(file).toContain('SP3;');
  expect(file).toMatch(/VS45/);

  await page.reload();
  await page.getByRole('button', { name: /^GOMLEK 01/ }).click();
  await app.tab('Çıktı').click();
  await paper(page, 'Rulo plotter').check();
  await expect(app.heading).toHaveText(/^Pastal 1, [2-9] adımda çizilir$/);
  await expect(page.getByRole('combobox', { name: 'Kalem' })).toHaveValue('3');
  await expect(speed).toHaveValue('45');
  await expect(step).toHaveValue('80');
});

test('nothing happens if the dialog is cancelled', async ({ app, page }) => {
  await app.openOutput();
  await page.getByRole('button', SAVE_PDF).click();
  await expect.poll(() => page.evaluate(() => window.pastalTest.calls['export_marker'])).toBe(1);
  await expect(page.getByRole('button', SAVE_PDF)).toBeFocused();
  await expect(page.getByText('Kaydedildi: pastal')).toBeHidden();
  await expect(page.getByRole('alert')).toBeHidden();
  await expect(app.tab('Çıktı')).toContainText('1 hazır');
  await page.getByRole('button', { name: 'Kumaş raporu' }).click();
  await page.getByRole('button', { name: 'Raporu PDF kaydet' }).click();
  await expect.poll(() => page.evaluate(() => window.pastalTest.calls['export_report'])).toBe(1);
  await expect(page.getByText('Kaydedildi: pastal')).toBeHidden();
  await expect(page.getByRole('alert')).toBeHidden();
});

test('the measured square says how wrong a printer is', async ({ app, page }) => {
  await app.openOutput();
  const field = page.getByRole('textbox', { name: /^Ölçtüğün kenar/ });
  const verdict = page.getByRole('region', { name: 'Önce ölçü sayfasını bas' });
  await expect(verdict).not.toContainText('Ölçü doğru');
  for (const [typed, text] of [
    ['100', 'Ölçü doğru'],
    ['99,5', 'Ölçü doğru'],
    ['97', 'Her şey %3,0 küçük çıkar'],
    ['101.2', 'Her şey %1,2 büyük çıkar'],
    ['9,7', 'yanlış yazılmış olabilir'],
    ['on', 'Bir sayı yaz']
  ] as const) {
    await field.fill(typed);
    await expect(verdict).toContainText(text);
  }
  await field.fill('97');
  await expect(verdict).toContainText('“Sayfaya sığdır” kapalı');
  // The measurement is about the printer, not about the file.
  await paper(page, 'A4 yazıcı').check();
  await expect(app.heading).toHaveText(/bölünür$/);
  await expect(field).toHaveValue('97');
});

test('a marker that was changed meanwhile is prepared again', async ({ app, page }) => {
  await app.openOutput();
  await changeMarker(app);
  await app.saveAs('eski.pdf');
  await page.getByRole('button', SAVE_PDF).click();
  await expect(page.getByText(/eski hâli kaydedilmedi/)).toBeVisible();
  await expect(app.saved('eski.pdf')).rejects.toThrow();
  await expect(app.heading).toHaveText(/bölünür$/);
  await app.saveAs('yeni.pdf');
  await page.getByRole('button', SAVE_PDF).click();
  await expect(page.getByText('Kaydedildi: yeni.pdf')).toBeVisible();
  await expect(page.getByText(/eski hâli kaydedilmedi/)).toBeHidden();
});

test('only the last of several quick choices counts', async ({ app, page }) => {
  await app.openOutput();
  // Slow answers, and the page has to stay usable meanwhile.
  await page.route('**/invoke/prepare_output', async (route) => {
    await new Promise((resolve) => setTimeout(resolve, 400));
    await route.continue();
  });
  const before = await page.evaluate(() => window.pastalTest.calls['prepare_output'] ?? 0);
  await paper(page, 'A4 yazıcı').check();
  await expect(app.heading).toHaveText('Pastal 1 hazırlanıyor');
  await expect(page.getByRole('button', { name: 'Dosya hazırlanıyor' })).toBeDisabled();
  await paper(page, 'Geniş yazıcı').check();
  await paper(page, 'A3 yazıcı').check();
  await paper(page, 'Rulo plotter').check();
  await expect(app.heading).toHaveText('Pastal 1, tek parça çizilir');
  await expect(page.getByRole('button', SAVE_PLOT)).toBeEnabled();
  const calls = await page.evaluate(() => window.pastalTest.calls['prepare_output'] ?? 0);
  // The first one had started, those in between were never made.
  expect(calls - before).toBe(2);
  expect(await page.evaluate(() => window.pastalTest.parallel['prepare_output'])).toBe(1);
});

test('a file that cannot be made is explained and can be tried again', async ({ app, page }) => {
  await app.makeMarker();
  const failure = { code: 'output_failed', message_key: 'error_output_failed', details: { reason: 'font' } };
  await app.fail('prepare_output', failure);
  await app.tab('Çıktı').click();
  await expect(page.getByRole('alert')).toHaveText('Dosya hazırlanamadı: font.');
  await app.fail('prepare_output', null);
  await page.getByRole('button', { name: 'Yeniden dene' }).click();
  await expect(app.heading).toHaveText(/bölünür$/);
  await expect(page.getByRole('alert')).toBeHidden();
});

test('there is no output while a marker breaks a rule', async ({ app, page }) => {
  await app.enterOrder({ M: 10 });
  await expect(app.tab('Çıktı')).toBeDisabled();
  await expect(app.tab('Çıktı')).toContainText('Önce plan');
  await app.plan();
  await expect(app.tab('Çıktı')).toBeEnabled();
  await app.tab('Pastal').click();
  await page.getByRole('button', { name: 'Elle düzelt' }).click();
  await page.getByRole('combobox', { name: 'Parça seç' }).selectOption({ index: 1 });
  await page.getByRole('textbox', { name: /^Açı/ }).fill('7');
  await page.getByRole('textbox', { name: /^Açı/ }).press('Enter');
  await expect(app.tab('Çıktı')).toBeDisabled();
  await expect(app.tab('Çıktı')).toContainText('1 geçersiz');
  await page.getByRole('button', { name: 'Geri al' }).click();
  await expect(app.tab('Çıktı')).toBeEnabled();
  // Broken by the time that the file is saved.
  await app.tab('Çıktı').click();
  await expect(app.heading).toHaveText(/bölünür$/);
  const edit = { kind: 'rotate', placement: 0, degrees: 7 };
  await app.command('apply_edit', { marker: 0, edit });
  await app.saveAs('bozuk.pdf');
  await page.getByRole('button', SAVE_PDF).click();
  await expect(app.heading).toHaveText('Çıktı henüz alınamaz');
  await expect(page.getByRole('main')).toContainText('1 pastal kurallara uymuyor');
  await expect(app.saved('bozuk.pdf')).rejects.toThrow();
  await page.getByRole('button', { name: 'Pastala dön' }).click();
  await expect(page.getByRole('heading', { name: /ihlal: / })).toBeVisible();
});

test('the words on the sheets follow the language of the page', async ({ app, page }) => {
  await app.openOutput();
  const request = page.waitForRequest('**/invoke/prepare_output');
  await page.getByRole('button', { name: 'EN, English' }).click();
  const { texts } = (await request).postDataJSON() as { texts: Record<string, string> };
  expect(texts).toMatchObject({ above: 'above', language: 'en' });
  expect(texts['title']).toMatch(/^GOMLEK 01, marker 1: M\d+$/);
  await expect(app.heading).toHaveText(/^Marker 1 takes \d+ sheets$/);
  const view = await app.command<OutputView>('prepare_output', {
    marker: 0,
    format: { kind: 'pdf', paper: 'a3' },
    texts
  });
  const { rows = 0, columns = 0 } = view.sheets ?? {};
  await expect(app.heading).toHaveText(`Marker 1 takes ${rows * columns} sheets`);
});
