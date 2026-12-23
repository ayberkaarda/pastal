import AxeBuilder from '@axe-core/playwright';
import type { Locator, Page } from '@playwright/test';
import { expect, SHIRT, test, type App } from './app';

const RULES = ['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa', 'best-practice'];

/** No known problem, and nothing that hangs out to the side. */
async function inspect(page: Page, screen: string): Promise<void> {
  const { violations } = await new AxeBuilder({ page }).withTags(RULES).analyze();
  const found = violations.map(({ id, nodes }) => `${id}: ${nodes.map((node) => node.html).join('\n  ')}`);
  expect(found, screen).toEqual([]);
  const wide = await page.evaluate(() => {
    const { scrollWidth, clientWidth } = document.documentElement;
    return scrollWidth - clientWidth;
  });
  expect(wide, `${screen} is too wide`).toBeLessThanOrEqual(0);
}

/** Goes through every screen of the app. */
async function tour(app: App, page: Page): Promise<void> {
  await app.start();
  await inspect(page, 'start without orders');
  await app.drop('defect-binary.dxf');
  await expect(page.getByRole('alert')).toBeVisible();
  await inspect(page, 'refused file');
  const questions = [
    ['defect-no-unit.dxf', 'SAGLAM ne kadar uzun?'],
    ['defect-no-grain-line.dxf', 'düz boy iplik nereye gidiyor?'],
    ['defect-small-gap.dxf', 'kapatılsın mı?'],
    ['defect-bad-quantity.dxf', 'kaç tane var?'],
    ['defect-unknown-layers.dxf', 'katmanındaki']
  ] as const;
  for (const [file, title] of questions) {
    await app.drop(file);
    await expect(app.heading).toContainText(title);
    await inspect(page, file);
  }
  await app.drop(SHIRT);
  await expect(app.heading).toHaveText('40 parça hazır');
  await page.getByRole('button', { name: 'YAKA: Ayarla' }).click();
  await inspect(page, 'summary');
  await app.tab('Kumaş').click();
  await page.getByRole('radio', { name: 'Ekose' }).check();
  await page.getByRole('button', { name: 'Hata işaretle' }).click();
  await expect(page.getByLabel(/^Baştan/)).toBeVisible();
  await inspect(page, 'cloth');
  await page.getByRole('button', { name: '1. hatayı sil' }).click();
  await page.getByRole('radio', { name: 'Düz kumaş' }).check();

  await app.tab('Kesim planı').click();
  await page.getByRole('button', { name: 'Renk ekle' }).click();
  await inspect(page, 'quantities');
  await page.getByRole('button', { name: 'Renk 2 rengini sil' }).click();
  const cell = page.getByLabel('Renk 1, M beden, istenen adet');
  await cell.fill('4');
  await cell.press('Tab');
  await app.plan();
  await inspect(page, 'plan');
  await page.getByRole('button', { name: 'Bu planla pastala geç' }).click();
  await expect(page.getByRole('heading', { name: /^6 kural/ })).toBeVisible();
  await inspect(page, 'valid marker');
  await page.getByRole('button', { name: 'Çıktıya geç' }).click();
  await expect(app.heading).toHaveText(/bölünür$/);
  await inspect(page, 'sheets');
  await page.getByRole('textbox', { name: /^Ölçtüğün kenar/ }).fill('97');
  await page.getByRole('radio', { name: /^Geniş yazıcı/ }).check();
  await expect(app.heading).toHaveText(/tek sayfaya sığar$/);
  await app.saveAs('pastal.pdf');
  await page.getByRole('button', { name: 'PDF olarak kaydet' }).click();
  await expect(page.getByText('Çıktısı alındı')).toBeVisible();
  await inspect(page, 'wide sheet and saved file');
  await page.getByRole('radio', { name: /^Rulo plotter/ }).check();
  await page.getByRole('checkbox', { name: 'Hızı ben vereyim' }).check();
  await page.getByRole('checkbox', { name: 'Kâğıdı adım adım ilerlet' }).check();
  await expect(app.heading).toHaveText(/çizilir$/);
  await inspect(page, 'plotter');
  await page.getByRole('button', { name: 'Kumaş raporu' }).click();
  await expect(app.heading).toHaveText(/kumaş ister$/);
  await inspect(page, 'cloth report');
  await app.tab('Pastal').click();
  await page.getByRole('radio', { name: '30 sn' }).check();
  await page.getByRole('button', { name: 'Aramayı başlat' }).click();
  await expect(page.locator('ol li').first()).toBeVisible({ timeout: 30_000 });
  await inspect(page, 'search');
  await page.getByRole('button', { name: 'Dur ve elle düzelt' }).click();
  await expect(page.getByRole('heading', { name: 'İhlal yok' })).toBeVisible();
  await inspect(page, 'editor');
  await page.getByRole('combobox', { name: 'Parça seç' }).selectOption({ index: 1 });
  await page.getByRole('textbox', { name: /^Açı/ }).fill('7');
  await page.getByRole('textbox', { name: /^Açı/ }).press('Enter');
  await expect(page.getByRole('heading', { name: /ihlal: / })).toBeVisible();
  await inspect(page, 'violation');

  await page.reload();
  await expect(page.getByRole('button', { name: /kaydından sürdür$/ })).toBeEnabled();
  await inspect(page, 'recovery');
}

test('no screen has a known accessibility problem', async ({ app, page }) => {
  test.slow();
  await tour(app, page);
});

test.describe('small window', () => {
  test.use({ viewport: { width: 1100, height: 700 } });
  test('every screen fits 1100 by 700', async ({ app, page }) => {
    test.slow();
    await tour(app, page);
  });
});

test.describe('large text', () => {
  // A zoom of 200 % leaves half of the pixels in both directions.
  test.use({ viewport: { width: 720, height: 450 }, deviceScaleFactor: 2 });
  test('every screen can be used at 200 % zoom', async ({ app, page }) => {
    test.slow();
    await tour(app, page);
  });
});

test('the page for a second window is accessible', async ({ app, page }) => {
  await app.start();
  await app.import(SHIRT);
  await app.fail('list_orders', { code: 'already_open', message_key: 'error_already_open', details: {} });
  await page.getByRole('button', { name: 'PASTAL, başlangıca dön' }).click();
  await expect(page.getByRole('heading', { name: 'PASTAL zaten açık' })).toBeVisible();
  await inspect(page, 'already open');
});

/** Moves the focus with the Tab key only. */
async function tabTo(page: Page, target: Locator): Promise<void> {
  await expect(target).toBeEnabled();
  for (let i = 0; i < 150; i++) {
    if (await target.evaluate((element) => element === document.activeElement)) return;
    await page.keyboard.press('Tab');
  }
  throw new Error(`Tab does not reach ${target.toString()}`);
}

test('from the file to an edited marker with the keyboard only', async ({ app, page }) => {
  const press = async (target: Locator, key = 'Enter') => {
    await tabTo(page, target);
    await page.keyboard.press(key);
  };
  const button = (name: string | RegExp) => page.getByRole('button', { name });

  await app.start();
  await page.request.post(`/bridge/${app.workspace}/choose/defect-no-grain-line.dxf`);
  await press(button('DXF aç'));
  await expect(app.heading).toContainText('düz boy iplik');
  await expect(app.heading).toBeFocused();
  await tabTo(page, page.getByRole('radio', { name: 'Parça boyunca' }));
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('radio', { name: 'Enine' })).toBeChecked();
  await press(button('Yönü onayla'));
  await expect(app.heading).toContainText('hazır');
  await press(button(/^Kumaşa geç/));
  await expect(app.heading).toBeFocused();

  await press(button('Hata işaretle'));
  await tabTo(page, page.getByRole('textbox', { name: /^Baştan/ }));
  await page.keyboard.press('Control+a');
  await page.keyboard.type('90');
  await press(button('1. hatayı sil'), 'Space');
  await expect(page.getByRole('heading', { name: 'Hata yok' })).toBeFocused();
  await press(button('Kesim planına geç'));

  const { sizes } = await app.order();
  await tabTo(page, page.getByLabel(new RegExp(`^Renk 1, ${sizes[0] ?? ''}.*istenen adet$`)));
  await page.keyboard.type('4');
  await press(button('Planı hesapla'));
  await expect(button('Bu planla pastala geç')).toBeVisible({ timeout: 60_000 });
  await press(button('Bu planla pastala geç'));
  await press(button('Elle düzelt'));
  await tabTo(page, page.getByRole('application'));
  await page.keyboard.press('Enter');
  await page.keyboard.press('ArrowRight');
  await expect(button('Geri al')).toBeEnabled();
  await page.keyboard.press('Control+z');
  await expect(button('Geri al')).toBeDisabled();
  await page.keyboard.press('Escape');
  await press(button('Düzeltmeyi bitir'));
  await expect(page.getByRole('heading', { name: /^6 kural/ })).toBeVisible();

  await press(button('Çıktıya geç'));
  await expect(app.heading).toBeFocused();
  await expect(app.heading).toHaveText(/bölünür$/);
  await tabTo(page, page.getByRole('application'));
  await page.keyboard.press('ArrowRight');
  await expect(page.getByRole('heading', { name: 'A2 sayfası' })).toBeVisible();
  await press(button('Altında B2'));
  await expect(page.getByRole('heading', { name: 'B2 sayfası' })).toBeVisible();
  await tabTo(page, page.getByRole('textbox', { name: /^Ölçtüğün kenar/ }));
  await page.keyboard.type('100');
  await expect(page.getByText('Ölçü doğru')).toBeVisible();
  await tabTo(page, page.getByRole('radio', { name: /^A3 yazıcı/ }));
  await page.keyboard.press('ArrowDown');
  await expect(page.getByRole('radio', { name: /^A4 yazıcı/ })).toBeChecked();
  await app.saveAs('klavye.pdf');
  await press(button('PDF olarak kaydet'));
  await expect(page.getByText('Kaydedildi: klavye.pdf')).toBeVisible();
  await expect(button('PDF olarak kaydet')).toBeFocused();
  await page.keyboard.press('Shift+Tab');
  await press(button('Kumaş raporu'));
  await expect(app.heading).toBeFocused();
  await expect(app.heading).toHaveText(/kumaş ister$/);
  await app.saveAs('klavye.csv');
  await press(button('Tabloları CSV kaydet'));
  await expect(page.getByText('Kaydedildi: klavye.csv')).toBeVisible();
});
