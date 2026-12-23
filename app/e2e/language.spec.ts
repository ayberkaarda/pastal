import { expect, SHIRT, test } from './app';

test('the whole way in English, and the choice is remembered', async ({ app, page }) => {
  await app.start();
  await page.getByRole('button', { name: 'EN, English' }).click();
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await app.drop('defect-not-a-dxf.dxf');
  await expect(page.getByRole('alert')).toContainText('This is not a DXF file.');
  await app.import(SHIRT);
  await expect(app.heading).toHaveText('40 pieces ready');
  await page.getByRole('navigation').getByRole('button', { name: /^Cloth/ }).click();
  const width = page.getByRole('textbox', { name: /^Full width/ });
  await width.fill('152,5');
  await width.press('Tab');
  await expect(width).toHaveValue('152.5');

  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('lang', 'en');
  await expect(page.getByRole('heading', { name: 'Recent orders' })).toBeVisible();
  await page.getByRole('button', { name: 'TR, Türkçe' }).click();
  await expect(page.getByRole('heading', { name: 'Son siparişler' })).toBeVisible();
});

test('changing the language keeps the place and the work', async ({ app, page }) => {
  await app.makeMarker({ M: 4 });
  await page.getByRole('button', { name: 'Elle düzelt' }).click();
  await page.getByRole('combobox', { name: 'Parça seç' }).selectOption({ index: 3 });
  await page.getByRole('button', { name: 'EN, English' }).click();
  await expect(app.heading).toHaveText('Marker 1: M4');
  await expect(page.getByRole('combobox', { name: 'Choose a piece' })).toHaveValue('2');
});
