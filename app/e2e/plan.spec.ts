import { expect, test } from './app';

test('quantities are entered by colour and size, or pasted', async ({ app, page }) => {
  await app.enterOrder({ S: 4, M: 6 });
  await expect(app.heading).toHaveText('10 adet nasıl kesilsin?');
  await page.getByRole('button', { name: 'Renk ekle' }).click();
  const second = page.getByLabel('2. rengin adı');
  await expect(second).toBeFocused();
  await second.fill('Beyaz');
  await second.press('Tab');
  await expect(page.getByRole('alert')).toHaveText('“Beyaz” iki kez yazılmış.');
  await second.fill('Lacivert');
  await second.press('Tab');
  await expect(page.getByRole('alert')).toHaveCount(0);

  const cell = page.getByLabel('Lacivert, M beden, istenen adet');
  await cell.fill('2,5');
  await cell.press('Tab');
  await expect(page.getByRole('alert')).toHaveText('Adet tam sayı olmalı.');

  await cell.evaluate((input) => {
    const clipboardData = new DataTransfer();
    clipboardData.setData('text/plain', '3\t5\n7\t9');
    input.dispatchEvent(new ClipboardEvent('paste', { clipboardData, bubbles: true, cancelable: true }));
  });
  await expect(app.heading).toHaveText('34 adet nasıl kesilsin?');
  expect((await app.order()).order).toEqual([
    { colour: 'Beyaz', size: 'S', quantity: 4 },
    { colour: 'Beyaz', size: 'M', quantity: 6 },
    { colour: 'Lacivert', size: 'M', quantity: 3 },
    { colour: 'Lacivert', size: 'L', quantity: 5 },
    { colour: 'Renk 3', size: 'M', quantity: 7 },
    { colour: 'Renk 3', size: 'L', quantity: 9 }
  ]);
  await page.getByRole('button', { name: 'Renk 3 rengini sil' }).click();
  await expect(app.heading).toHaveText('18 adet nasıl kesilsin?');
});

test('a plan is made, chosen and marked when it is out of date', async ({ app, page }) => {
  await app.enterOrder({ S: 5, M: 10, L: 5 });
  await app.plan();
  const { plans } = await app.order();
  const plan = plans?.plans[plans.chosen];
  await expect(app.heading).toHaveText(`20 adet, ${plan?.lays.length ?? 0} serimde kesilir`);
  await expect(page.getByRole('region', { name: /^Serim \d$/ })).toHaveCount(plan?.lays.length ?? 0);
  await expect(page.getByRole('img', { name: /^Serim 1, / })).toBeVisible();
  const claim = plans?.proven ? 'daha iyi plan yok, kanıtlandı' : 'Daha iyi bir plan olabilir';
  await expect(page.getByText(claim)).toBeVisible();

  const radios = page.getByRole('group', { name: 'Hangi planla keselim?' }).getByRole('radio');
  await expect(radios).toHaveCount(plans?.plans.length ?? 0);
  if ((plans?.plans.length ?? 0) > 1) {
    await radios.nth(1).check();
    await expect.poll(async () => (await app.order()).plans?.chosen).toBe(1);
  }

  const cell = page.getByLabel('Beyaz, M beden, istenen adet');
  await cell.fill('12');
  await cell.press('Tab');
  await expect(page.getByText('Bu plan eski')).toBeVisible();
  await expect(app.tab('Pastal')).toContainText('Yenilenmeli');
  await expect(page.getByRole('button', { name: 'Bu planla pastala geç' })).toHaveCount(0);
  await app.plan();
  await expect(app.heading).toHaveText(/^22 adet/);
});

test('planning can be stopped, and limits that contradict are explained', async ({ app, page }) => {
  await app.enterOrder({ S: 60, M: 90, L: 120, XL: 60, XXL: 30 });
  await page.getByRole('button', { name: 'Planı hesapla' }).click();
  await expect(page.getByText('Plan hesaplanıyor')).toBeVisible();
  await page.getByRole('button', { name: 'Durdur' }).click();
  await expect(page.getByRole('alert')).toHaveText('Hesap durduruldu. Önceki durum değişmedi.');

  const table = page.getByLabel(/^En uzun pastal/);
  await table.fill('0,5');
  await table.press('Tab');
  await page.getByRole('button', { name: 'Planı hesapla' }).click();
  await expect(page.getByRole('alert')).toContainText('masaya sığmıyor');
});
