import { expect, SHIRT, test } from './app';

test.beforeEach(async ({ app }) => {
  await app.start();
  await app.import(SHIRT);
  await app.tab('Kumaş').click();
  await expect(app.heading).toHaveText('Bu kumaş neye izin veriyor?');
});

test('every property of the cloth can be set', async ({ app, page }) => {
  const type = async (label: RegExp, value: string) => {
    const field = page.getByRole('textbox', { name: label });
    await field.fill(value);
    await field.press('Tab');
  };
  await type(/^Kullanılır en/, '148');
  await expect(page.getByText('Kenarlarda 1,0 cm pay kalır.')).toBeVisible();
  await type(/^Açık en/, '160.5');
  await expect(page.getByLabel(/^Kullanılır en/)).toHaveValue('158,5');
  await page.getByRole('radio', { name: 'Giysi içinde tek yön' }).check();
  await page.getByRole('radio', { name: 'Ekose' }).check();
  await type(/^Boy tekrarı/, '6,5');
  await type(/^En tekrarı/, '4');
  await type(/^Boyda/, '3');
  await type(/^Ende/, '2,5');
  await page.getByRole('radio', { name: 'Yüz yüze' }).check();
  await type(/^Parça arası/, '3');
  await expect(app.tab('Kumaş')).toContainText('En 159 cm');

  await expect
    .poll(async () => (await app.order()).cloth)
    .toEqual({
      form: 'open_width',
      width: 1605,
      selvedge: 10,
      nap: 'per_garment',
      repeat_x: 65,
      repeat_y: 40,
      shrinkage_length: 3,
      shrinkage_width: 2.5,
      spreading: 'face_to_face',
      min_gap: 3,
      flaws: []
    });

  await page.getByRole('radio', { name: 'Çizgili' }).check();
  await page.getByRole('radio', { name: 'Enine', exact: true }).check();
  await page.getByRole('radio', { name: 'Tüp' }).check();
  await expect(page.getByRole('radio', { name: 'Yüz yukarı' })).toBeDisabled();
  await expect
    .poll(async () => (await app.order()).cloth)
    .toMatchObject({ repeat_x: 65, repeat_y: null, form: 'tubular' });
});

test('a wrong value is explained and nothing is lost', async ({ app, page }) => {
  const width = page.getByRole('textbox', { name: /^Açık en/ });
  await width.fill('9999');
  await width.press('Tab');
  await expect(page.getByRole('alert')).toHaveText('10 cm ile 500 cm arasında olmalı.');
  await expect(width).toHaveAttribute('aria-invalid', 'true');
  await expect(width).toHaveValue('9999');
  await width.fill('en');
  await width.press('Tab');
  await expect(page.getByRole('alert')).toContainText('Bir sayı yaz');
  await width.press('Escape');
  await expect(width).toHaveValue('150');
  await expect(page.getByRole('alert')).toHaveCount(0);
  expect((await app.order()).cloth.width).toBe(1500);
});

test('flaws are marked with a click or typed, and removed', async ({ app, page }) => {
  const cloth = page.getByRole('img', { name: /Kumaşın çizimi/ });
  await cloth.click({ position: { x: 900, y: 200 } });
  await expect(page.getByText('1 hata işaretli')).toBeVisible();
  const [flaw] = (await app.order()).cloth.flaws;
  expect(flaw?.x).toBeGreaterThan(3500);
  expect(flaw).toMatchObject({ length: 50, width: 50 });

  await page.getByRole('button', { name: 'Hata işaretle' }).click();
  await page.getByLabel(/^Baştan/).fill('118');
  await page.getByLabel(/^Baştan/).press('Tab');
  await page.getByLabel(/^Boyu/).fill('9');
  await page.getByLabel(/^Boyu/).press('Tab');
  await expect(page.getByText('118. cm, 9 × 5 cm')).toBeVisible();
  await page.getByRole('button', { name: '1. hatayı sil' }).click();
  await expect(page.getByRole('heading', { name: '1 hata işaretli' })).toBeFocused();
  expect((await app.order()).cloth.flaws).toMatchObject([{ x: 1180, length: 90 }]);
});
