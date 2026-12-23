import { expect, SHIRT, test } from './app';

test('the unit is chosen from lengths, before anything else', async ({ app, page }) => {
  await app.start();
  await app.import('defect-no-unit.dxf');
  await expect(app.heading).toHaveText('SAGLAM ne kadar uzun?');
  await expect(app.heading).toBeFocused();
  await expect(page.getByText('Dosyada birim yazmıyor.')).toBeVisible();
  await expect(page.getByRole('button', { name: 'Bir ölçü seç' })).toBeDisabled();

  await page.getByRole('radio', { name: /30,0 cm/ }).check();
  await page.getByRole('button', { name: 'Milimetre, sıradaki' }).click();
  await expect(app.heading).toHaveText(/parça hazır/);
  await expect(page.getByText('Milimetre seçildi.')).toBeVisible();

  // The same question can be opened again, now with the real outline.
  await page.getByRole('button', { name: 'Birim: Değiştir' }).click();
  await page.getByRole('radio', { name: /3,00 m/ }).check();
  await page.getByRole('button', { name: 'Santimetre, sıradaki' }).click();
  await expect(page.getByText('Santimetre seçildi.')).toBeVisible();
  expect((await app.order()).unit).toBe('centimetre');
});

test('a file without a unit can be left alone', async ({ app, page }) => {
  await app.start();
  await app.import('defect-implausible-unit.dxf');
  await expect(page.getByText('Dosyadaki birimle parçalar inandırıcı değil.')).toBeVisible();
  await page.getByRole('button', { name: 'Vazgeç' }).click();
  await expect(page.getByText('Henüz sipariş yok.')).toBeVisible();
});

test('the grain can be given along, across or by two points', async ({ app, page }) => {
  await app.start();
  await app.import('defect-no-grain-line.dxf');
  await expect(app.heading).toHaveText('CEP, M: düz boy iplik nereye gidiyor?');
  await expect(page.getByRole('radio', { name: 'Parça boyunca' })).toBeChecked();

  await page.getByRole('radio', { name: 'Çizgiyi ben çizeceğim' }).check();
  const confirm = page.getByRole('button', { name: 'Yönü onayla' });
  await expect(confirm).toBeDisabled();
  const picture = page.getByRole('img', { name: /iplik yönü/ });
  const box = await picture.boundingBox();
  if (!box) throw new Error('the picture is not visible');
  const middle = { x: box.width / 2, y: box.height / 2 };
  await picture.click({ position: { x: middle.x - 80, y: middle.y + 80 } });
  await expect(confirm).toBeDisabled();
  await picture.click({ position: { x: middle.x + 80, y: middle.y - 80 } });
  await expect(page.getByLabel(/^Açı/)).toHaveValue(/^4[45](,\d)?$/);

  // The keyboard reaches the same with a number.
  await page.getByLabel(/^Açı/).fill('90');
  await page.getByLabel(/^Açı/).press('Tab');
  await confirm.click();
  await expect(page.getByText('İplik yönü 90° olarak seçildi.')).toBeVisible();
  const [question] = (await app.order()).pieces.flatMap((piece) => piece.answered);
  expect(question?.answer).toEqual({ kind: 'grain', degrees: 90 });

  // The answer can be taken back and the piece left out instead.
  await page.getByRole('button', { name: 'CEP, M: Değiştir' }).click();
  await expect(app.heading).toContainText('düz boy iplik nereye gidiyor?');
  await page.getByRole('button', { name: 'Bu parçayı pastala alma' }).click();
  await expect(page.getByText('Pastala alınmadı.')).toBeVisible();
  await expect(app.heading).toContainText('1 tanesi dışarıda');
});

test('a gap in the outline is shown and closed', async ({ app, page }) => {
  await app.start();
  await app.import('defect-small-gap.dxf');
  await expect(app.heading).toHaveText('CEP, M: 0,3 mm açıklık kapatılsın mı?');
  await expect(page.getByRole('img', { name: /açıklığın yeri/ })).toBeVisible();
  await page.getByRole('button', { name: 'Düz çizgiyle kapat' }).click();
  await expect(page.getByText('0,3 mm açıklık düz çizgiyle kapatıldı.')).toBeVisible();
});

test('the quantity is asked when the file has none', async ({ app, page }) => {
  await app.start();
  await app.import('defect-bad-quantity.dxf');
  await expect(app.heading).toContainText('bir giyside kaç tane var?');
  await page.getByRole('button', { name: 'Aynası: bir artır' }).click();
  await page.getByLabel('Çizildiği gibi', { exact: true }).fill('3');
  await page.getByRole('button', { name: 'Giyside 4 tane' }).click();
  await expect(page.getByText('Giyside 3 + 1 ayna.')).toBeVisible();
  const piece = (await app.order()).pieces.find(({ answered }) => answered.length > 0);
  expect(piece).toMatchObject({ as_drawn: 3, mirrored: 1 });
});

test('unknown layers are asked one after the other', async ({ app, page }) => {
  await app.start();
  await app.import('defect-unknown-layers.dxf');
  await expect(app.heading).toContainText('“42” katmanındaki');
  await expect(page.getByText('Karar 1 / 2.')).toBeVisible();
  await page.getByRole('radio', { name: 'İç çizgi' }).check();
  await page.getByRole('button', { name: 'Katmanı onayla' }).click();
  await expect(app.heading).toContainText('“KALEM” katmanındaki');
  await expect(app.heading).toBeFocused();

  await page.getByRole('button', { name: 'Önceki karar' }).click();
  await expect(app.heading).toContainText('“42” katmanındaki');
  await page.getByRole('radio', { name: 'İç kesim' }).check();
  await page.getByRole('button', { name: 'Katmanı onayla' }).click();
  await expect(app.heading).toContainText('“KALEM” katmanındaki');
  await page.getByRole('radio', { name: 'Yok say' }).check();
  await page.getByRole('button', { name: 'Katmanı onayla' }).click();
  await expect(page.getByText('2 çizgi: İç kesim.')).toBeVisible();
  const { layers } = await app.order();
  expect(layers.map((layer) => layer.decision)).toEqual(['cutouts', 'ignore']);
});

test('the summary shows every note and every block that was left out', async ({ app, page }) => {
  await app.start();
  await app.import('defect-open-contour.dxf');
  await expect(app.heading).toContainText('dışarıda');
  await expect(page.getByText('Kapalı kesim çizgisi yok.')).toBeVisible();
  await page.getByRole('button', { name: 'PASTAL, başlangıca dön' }).click();
  await app.import('defect-tilted-contour.dxf');
  await expect(app.heading).toContainText('parça');
  const { notes } = await app.order();
  await expect(page.getByText(/\d+\. satır/)).toHaveCount(notes.length);
});

test('rules are set for all sizes of a pattern', async ({ app, page }) => {
  await app.start();
  await app.import(SHIRT);
  await page.getByRole('button', { name: 'YAKA: Ayarla' }).click();
  const rules = page.getByRole('group', { name: 'YAKA için kurallar' });
  await rules.getByLabel('İpliğe dik de konabilir').check();
  await expect(page.getByRole('row', { name: /^YAKA (?!AYAGI)/ })).toContainText('Enine de konur');
  await rules.getByLabel('Kumaş hatasının üstüne gelebilir').check();
  await rules.getByLabel(/^En çok eğilme/).fill('60');
  await rules.getByLabel(/^En çok eğilme/).press('Tab');
  await expect(rules.getByRole('alert')).toHaveText('0 ile 45 arasında olmalı.');
  await rules.getByLabel(/^En çok eğilme/).fill('1,5');
  await rules.getByLabel(/^En çok eğilme/).press('Tab');
  await expect(page.getByRole('row', { name: /^YAKA (?!AYAGI)/ })).toContainText('en çok 1,5° eğik');

  const pieces = (await app.order()).pieces.filter(({ name }) => name === 'YAKA');
  expect(pieces).toHaveLength(5);
  for (const { rules: own } of pieces) {
    expect(own).toMatchObject({ any_quarter_turn: true, accepts_flaws: true, max_tilt: 1.5 });
  }
  await rules.getByLabel('Pastala girer').uncheck();
  await expect(app.heading).toHaveText('35 parça hazır, 5 tanesi dışarıda');
  await expect(page.getByText('YAKA kesilmiyor')).toBeVisible();
});
