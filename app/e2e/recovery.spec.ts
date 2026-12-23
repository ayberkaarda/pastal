import { expect, test } from './app';

test('work goes on after the page was lost', async ({ app, page }) => {
  await app.makeMarker({ M: 4 });
  await page.getByRole('button', { name: 'Elle düzelt' }).click();
  await page.getByRole('combobox', { name: 'Parça seç' }).selectOption({ index: 1 });
  await page.getByLabel(/^Açı/).fill('7');
  await page.getByLabel(/^Açı/).press('Enter');
  await expect(page.getByRole('heading', { name: /ihlal: / })).toBeVisible();
  const before = await app.marker();

  await page.reload();
  await expect(page.getByRole('heading', { name: 'Program kapandı, işin duruyor' })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Program kapandı' })).toContainText(/\d+ ihlal/);
  await page.getByRole('button', { name: /kaydından sürdür$/ }).click();
  await expect(page.getByRole('heading', { name: /ihlal: / })).toBeVisible();
  // Only the steps that could be undone are gone.
  expect(await app.marker()).toEqual({ ...before, can_undo: false });
});

test('an earlier version can be opened instead', async ({ app, page }) => {
  await app.makeMarker({ M: 4 });
  await page.reload();
  // The program keeps the order as it was before the plan was taken over.
  await page.getByRole('button', { name: /kaydına dön$/ }).click();
  await expect(app.heading).toHaveText('4 adet nasıl kesilsin?');
  expect((await app.order()).plans).toBeNull();
});
