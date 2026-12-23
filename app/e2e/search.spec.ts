import { expect, test } from './app';

const FAST = { M: 4 };

test('a search is watched, stopped and checked', async ({ app, page }) => {
  await app.makeMarker(FAST);
  await expect(page.getByRole('heading', { name: '6 kural denetlendi, 6’sı sağlanıyor' })).toBeVisible();
  const before = await app.marker();
  await page.getByRole('radio', { name: '30 sn' }).check();
  await page.getByRole('button', { name: 'Aramayı başlat' }).click();
  await expect(app.heading).toHaveText('Pastal 1 kısalıyor');
  await expect(page.getByText('Süreye bağlı arama aynen yinelenmez.')).toBeVisible();
  await expect(app.tab('Pastal')).toContainText('aran', { ignoreCase: true });
  // The first complete marker of the search has arrived when time goes on.
  await expect(page.locator('dd').last()).toContainText(/0:2\d/);
  await expect(page.locator('ol li').first()).toBeVisible({ timeout: 30_000 });
  await page.getByRole('button', { name: 'Dur, bu pastalı al' }).click();

  await expect(page.getByRole('heading', { name: '6 kural denetlendi, 6’sı sağlanıyor' })).toBeVisible();
  await expect(page.getByText(/^Arama pastalı .* kısalttı\.$/)).toBeVisible();
  await expect(page.getByText(/Süreye bağlı arama aynen yinelenmez/)).toBeVisible();
  const after = await app.marker();
  expect(after.length).toBeLessThan(before.length);
  expect(after.violations).toEqual([]);
});

test('locked pieces stay where they are, and the work goes on by hand', async ({ app, page }) => {
  await app.makeMarker(FAST);
  await page.getByRole('button', { name: 'Elle düzelt' }).click();
  const canvas = page.getByRole('application');
  await canvas.focus();
  await canvas.press('Enter');
  await canvas.press('l');
  await expect(page.getByText('Kilitli 1 parça yerinde kalır')).toBeVisible();
  const [locked] = (await app.marker()).placements;

  await page.getByRole('radio', { name: '30 sn' }).check();
  await page.getByRole('button', { name: 'Yeniden ara' }).click();
  const stop = page.getByRole('button', { name: 'Dur ve elle düzelt' });
  await expect(page.locator('dd').last()).toContainText(/0:2\d/);
  await stop.click();
  // By hand again, or the reason why the search has found nothing yet.
  await expect(stop).toBeHidden();
  const kept = (await app.marker()).placements.find((placement) => placement.locked);
  expect(kept).toEqual(locked);
});

test('a result is refused when the order was changed meanwhile', async ({ app, page }) => {
  await app.makeMarker(FAST);
  const before = await app.marker();
  await page.getByRole('radio', { name: '30 sn' }).check();
  await page.getByRole('button', { name: 'Aramayı başlat' }).click();
  await expect(page.locator('ol li').first()).toBeVisible({ timeout: 30_000 });
  await page.getByRole('button', { name: 'GOMLEK 01: Adını değiştir' }).click();
  await page.getByLabel('Siparişin adı').fill('Yaz gömleği');
  await page.getByLabel('Siparişin adı').press('Enter');
  await page.getByRole('button', { name: 'Dur, bu pastalı al' }).click();
  await expect(page.getByText(/İş sürerken sipariş değişti\. Sonuç kullanılmadı/)).toBeVisible();
  expect((await app.marker()).placements).toEqual(before.placements);
});
