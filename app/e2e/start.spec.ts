import { expect, SHIRT, test } from './app';

test('the first screen is Turkish and says that files stay here', async ({ app, page }) => {
  await app.start();
  await expect(page.locator('html')).toHaveAttribute('lang', 'tr');
  await expect(page.getByRole('heading', { name: 'Son siparişler' })).toBeVisible();
  await expect(page.getByText('Henüz sipariş yok.')).toBeVisible();
  await expect(page.getByText('Dosyaların bu bilgisayarda durur')).toBeVisible();
});

test('the built page needs no inline style or script', async ({ page, baseURL }) => {
  const html = await (await page.request.get(baseURL ?? '/')).text();
  expect(html).not.toMatch(/\sstyle=|<style|javascript:|\son\w+=/i);
  for (const [, attributes, body] of html.matchAll(/<script([^>]*)>([^]*?)<\/script>/g)) {
    expect(attributes).toContain('src=');
    expect(body).toBe('');
  }
});

test('the bundled font covers the Turkish letters', async ({ app, page }) => {
  await app.start();
  const loaded = await page.evaluate(async () => {
    const faces = await document.fonts.load("800 18px 'Sofia Sans'", 'ğĞıİşŞçÇöÖüÜ');
    return faces.length > 1 && faces.every((face) => face.status === 'loaded');
  });
  expect(loaded).toBe(true);
});

const REFUSED = [
  ['defect-binary.dxf', 'Bu ikili DXF.'],
  ['defect-not-a-dxf.dxf', 'Bu bir DXF dosyası değil.'],
  ['defect-renamed-dwg.dxf', 'Bu bir DWG dosyası.'],
  ['defect-bad-group-code.dxf', 'satırda bozuk.']
] as const;

test('a file that cannot be read is named with the reason', async ({ app, page }) => {
  await app.start();
  for (const [file, reason] of REFUSED) {
    await app.drop(file);
    await expect(page.getByRole('alert')).toContainText(file);
    await expect(page.getByRole('alert')).toContainText(reason);
  }
  await app.import(SHIRT);
  await expect(app.heading).toHaveText('40 parça hazır');
});

test('dropping a file on the window starts an order', async ({ app, page }) => {
  await app.start();
  await app.emit('file://hover', true);
  await expect(page.getByText('Bırak, okuyalım.')).toBeVisible();
  await app.emit('file://hover', false);
  await app.drop(SHIRT);
  await expect(app.heading).toHaveText('40 parça hazır');
  await expect(app.heading).toBeFocused();

  // Another file closes this order and keeps it.
  await app.emit('file://hover', true);
  await expect(page.getByText('Dosyayı bırakırsan yeni sipariş açılır.')).toBeVisible();
  await app.drop('defect-small-gap.dxf');
  await expect(app.heading).toContainText('açıklık kapatılsın mı?');
  await page.getByRole('button', { name: 'PASTAL, başlangıca dön' }).click();
  await expect(page.getByRole('button', { name: /^GOMLEK 01/ })).toBeVisible();
});

test('orders are listed with what is left to do', async ({ app, page }) => {
  await app.start();
  await app.import('defect-unknown-layers.dxf');
  await expect(app.heading).toContainText('katmanındaki çizgiler');
  await page.getByRole('button', { name: 'DENEME: Adını değiştir' }).click();
  await page.getByLabel('Siparişin adı').fill('Cepler');
  await page.getByLabel('Siparişin adı').press('Enter');
  await expect(page.getByRole('button', { name: 'Cepler: Adını değiştir' })).toBeFocused();
  await page.getByRole('button', { name: 'PASTAL, başlangıca dön' }).click();

  await expect(page.getByRole('row', { name: /Cepler/ })).toContainText('2 karar bekliyor');
  await page.getByRole('button', { name: /^Cepler/ }).click();
  await expect(app.heading).toContainText('katmanındaki çizgiler');
});

test('a second window explains that the orders are open elsewhere', async ({ app, page }) => {
  await app.start();
  await app.fail('list_orders', { code: 'already_open', message_key: 'error.already_open', details: {} });
  await app.import(SHIRT);
  await page.getByRole('button', { name: 'PASTAL, başlangıca dön' }).click();
  await expect(page.getByRole('heading', { name: 'PASTAL zaten açık' })).toBeVisible();
  await app.fail('list_orders', null);
  await page.getByRole('button', { name: 'Yeniden dene' }).click();
  await expect(page.getByRole('button', { name: /^GOMLEK 01/ })).toBeVisible();
});

test('a failed save is shown until it works again', async ({ app, page }) => {
  await app.start();
  await app.import(SHIRT);
  await expect(app.heading).toHaveText('40 parça hazır');
  const error = { code: 'file_io', message_key: 'error.file_io', details: { reason: 'disk full' } };
  await app.emit('project://saved', { at: Date.now(), error });
  const notice = page.getByRole('alert');
  await expect(notice).toContainText('Son değişiklik kaydedilemedi');
  await expect(notice).toContainText('disk full');
  await expect(page.getByRole('banner')).not.toContainText(/kayded/i);

  await page.getByRole('button', { name: 'Şimdi kaydet' }).click();
  await expect(notice).toBeHidden();
});
