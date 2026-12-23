import type { Page } from '@playwright/test';
import type { ReportView } from '../src/lib/bindings/ReportView.js';
import { expect, test } from './app';

const TABLES = ['Renk renk', 'Serim serim', 'Parça parça'];

/** The cells of a table on the screen. */
async function cellsOf(page: Page, title: string): Promise<string[][]> {
  const rows = await page.getByRole('region', { name: title }).getByRole('row').all();
  return Promise.all(rows.map((row) => row.locator('th, td').allInnerTexts()));
}

test('the report shows and saves the same numbers', async ({ app, page }) => {
  await app.openOutput({ M: 10, L: 6 });
  await page.getByRole('button', { name: 'Kumaş raporu' }).click();
  await expect(app.heading).toHaveText(/^Bu sipariş [\d.,]+\sm kumaş ister$/);
  const report = await app.command<ReportView>('get_report');
  const comma = (value: number, digits: number) => value.toFixed(digits).replace('.', ',');
  await expect(app.heading).toContainText(comma(report.cloth / 1000, 1));
  await expect(page.locator('dl')).toContainText(comma(report.per_garment / 1000, 2));
  await expect(page.locator('dl')).toContainText(`%${comma(report.waste, 1)}`);

  // The bars are divided like the cloth of the whole order.
  const bar = await page.getByRole('region', { name: 'Renk renk kumaş' }).getByRole('listitem').innerText();
  const all = [report.pieces_area, report.gaps_area, report.ends_area];
  for (const area of all) expect(bar).toContain(comma(area / report.width / 1000, 1));

  const tables = await Promise.all(TABLES.map((title) => cellsOf(page, title)));
  expect(tables[0]).toHaveLength(3);
  expect(tables[0]?.[1]?.slice(0, 3)).toEqual(['Beyaz', '16', String(report.cut)]);
  expect(tables[1]).toHaveLength(report.lays.length + 2);

  await app.saveAs('rapor.csv');
  await page.getByRole('button', { name: 'Tabloları CSV kaydet' }).click();
  await expect(page.getByText('Kaydedildi: rapor.csv')).toBeVisible();
  const csv = (await app.saved('rapor.csv')).toString('utf8');
  expect(csv.startsWith('\ufeff')).toBe(true);
  const lines = csv.slice(1).trimEnd().split('\r\n').map((line) => line.split(';'));
  const expected = tables.flatMap((rows, i) => [...(i > 0 ? [['']] : []), [TABLES[i]], ...rows]);
  expect(lines).toEqual(expected);

  await app.saveAs('rapor.pdf');
  await page.getByRole('button', { name: 'Raporu PDF kaydet' }).click();
  await expect(page.getByText('Kaydedildi: rapor.pdf')).toBeVisible();
  expect((await app.saved('rapor.pdf')).subarray(0, 5).toString('latin1')).toBe('%PDF-');
  // A report is not a file for the printer of the marker.
  await expect(app.tab('Çıktı')).toContainText('hazır');

  await page.getByRole('button', { name: 'EN, English' }).click();
  await expect(app.heading).toHaveText(/^This order needs [\d.,]+\sm of cloth$/);
  await app.saveAs('report.csv');
  await page.getByRole('button', { name: 'Save the tables as CSV' }).click();
  await expect(page.getByText('Saved: report.csv')).toBeVisible();
  const english = (await app.saved('report.csv')).toString('utf8');
  expect(english).toContain('Colour,Ordered,Cut,Plies,"Cloth, m"');
  expect(english).toContain(`Total,16,${report.cut},${report.plies},${(report.cloth / 1000).toFixed(1)}`);
});

test('other plans are compared by their cloth', async ({ app, page }) => {
  await app.openOutput({ S: 30, M: 50, L: 40, XL: 20 });
  await page.getByRole('button', { name: 'Kumaş raporu' }).click();
  const report = await app.command<ReportView>('get_report');
  test.skip(report.others.length === 0, 'there is only one plan');
  const aside = page.getByRole('complementary');
  for (const { lays } of report.others) await expect(aside).toContainText(`${lays} serimli plan`);
  await aside.getByRole('button', { name: 'Planları karşılaştır' }).click();
  await expect(page.getByText('Hangi planla keselim?')).toBeVisible();
});

test('a report that cannot be made is explained', async ({ app, page }) => {
  await app.openOutput();
  await app.fail('get_report', { code: 'marker_not_valid', message_key: '', details: { count: '2' } });
  await page.getByRole('button', { name: 'Kumaş raporu' }).click();
  await expect(app.heading).toHaveText('Rapor hesaplanamadı');
  await expect(page.getByRole('main')).toContainText('2 pastal kurallara uymuyor');
  await expect(page.getByRole('button', { name: 'Raporu PDF kaydet' })).toBeDisabled();
  await app.fail('get_report', null);
  await page.getByRole('button', { name: 'Yeniden dene' }).click();
  await expect(app.heading).toHaveText(/kumaş ister$/);
});
