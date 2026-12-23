import { test as base, expect, type Locator, type Page } from '@playwright/test';
import type { CommandError } from '../src/lib/bindings/CommandError.js';
import type { MarkerView } from '../src/lib/bindings/MarkerView.js';
import type { OrderView } from '../src/lib/bindings/OrderView.js';
import { installTransport } from './transport';

export const SHIRT = 'shirt-five-sizes.dxf';

export type Step = 'Kalıplar' | 'Kumaş' | 'Kesim planı' | 'Pastal' | 'Çıktı';

/** The app in a browser, with its own workspace on the bridge. */
export class App {
  constructor(
    readonly page: Page,
    readonly workspace: string
  ) {}

  private get address(): string {
    return `/bridge/${this.workspace}`;
  }

  async install(): Promise<void> {
    await this.page.addInitScript(installTransport, this.address);
  }

  /** Runs a command beside the page. */
  async command<T>(name: string, args: Record<string, unknown> = {}): Promise<T> {
    const response = await this.page.request.post(`${this.address}/invoke/${name}`, { data: args });
    if (!response.ok()) throw new Error(`${name}: ${await response.text()}`);
    return (await response.json()) as T;
  }

  order(): Promise<OrderView> {
    return this.command('get_order');
  }

  marker(marker = 0): Promise<MarkerView> {
    return this.command('get_marker', { marker });
  }

  /** Opens the start screen. */
  async start(): Promise<void> {
    await this.page.goto('/');
    await expect(this.page.getByRole('heading', { level: 1, name: 'PASTAL' })).toBeVisible();
  }

  /** Chooses a pattern file as if in the dialog of the system. */
  async import(file: string): Promise<void> {
    await this.page.request.post(`${this.address}/choose/${file}`);
    await this.page.getByRole('button', { name: /^(DXF aç|Open DXF)$/ }).click();
  }

  async drop(file: string): Promise<void> {
    await this.page.request.post(`${this.address}/drop/${file}`);
  }

  /** The name that the next save dialog answers with. Without one it is cancelled. */
  async saveAs(file: string): Promise<void> {
    await this.page.request.post(`${this.address}/save/${file}`);
  }

  /** The content of a file that was saved. */
  async saved(file: string): Promise<Buffer> {
    const response = await this.page.request.get(`${this.address}/saved/${file}`);
    if (!response.ok()) throw new Error(`${file}: ${await response.text()}`);
    return Buffer.from((await response.json()) as string, 'base64');
  }

  /** Makes a command fail, or work again. */
  async fail(command: string, error: CommandError | null): Promise<void> {
    await this.page.evaluate(
      ([name, failure]) => {
        window.pastalTest.failures[name] = failure ?? undefined;
      },
      [command, error] as const
    );
  }

  async emit(name: string, payload: unknown): Promise<void> {
    await this.page.evaluate(([event, data]) => {
      window.pastalTest.emit(event, data);
    }, [name, payload] as const);
  }

  tab(step: Step): Locator {
    return this.page.getByRole('navigation').getByRole('button', { name: new RegExp(`^${step}`) });
  }

  get heading(): Locator {
    return this.page.getByRole('heading', { level: 1 });
  }

  /** Imports the shirt and enters quantities by size on the plan screen. */
  async enterOrder(quantities: Readonly<Record<string, number>>, colour = 'Beyaz'): Promise<void> {
    await this.start();
    await this.import(SHIRT);
    await expect(this.heading).toHaveText('40 parça hazır');
    await this.tab('Kesim planı').click();
    await this.page.getByLabel('1. rengin adı').fill(colour);
    await this.page.getByLabel('1. rengin adı').press('Tab');
    for (const [size, count] of Object.entries(quantities)) {
      const cell = this.page.getByLabel(`${colour}, ${size} beden, istenen adet`);
      await cell.fill(String(count));
      await cell.press('Tab');
    }
  }

  /** Makes the plan and waits for it. */
  async plan(): Promise<void> {
    await this.page.getByRole('button', { name: /^(Planı hesapla|Yeniden hesapla)$/ }).click();
    await expect(this.page.getByRole('button', { name: 'Bu planla pastala geç' })).toBeVisible({
      timeout: 60_000
    });
  }

  /** Everything up to a small marker with the garments of one lay. */
  async makeMarker(quantities: Readonly<Record<string, number>> = { M: 10 }): Promise<void> {
    await this.enterOrder(quantities);
    await this.plan();
    await this.page.getByRole('button', { name: 'Bu planla pastala geç' }).click();
    await expect(this.heading).toHaveText(/^Pastal 1/);
  }

  /** From a small marker to the finished file of the first format. */
  async openOutput(quantities?: Readonly<Record<string, number>>): Promise<void> {
    await this.makeMarker(quantities);
    await this.tab('Çıktı').click();
    await expect(this.heading).toHaveText(/^Pastal 1, \d+ sayfaya bölünür$/);
  }
}

export const test = base.extend<{ app: App }>({
  app: async ({ page, baseURL }, use, info) => {
    const problems: string[] = [];
    page.on('pageerror', (error) => problems.push(error.message));
    page.on('request', (request) => {
      const { protocol, origin } = new URL(request.url());
      if (protocol !== 'blob:' && origin !== baseURL) problems.push(`request to ${request.url()}`);
    });
    const app = new App(page, `${info.testId}-${info.retry}-${info.repeatEachIndex}`);
    await app.install();
    await use(app);
    // Holds for every test: no errors, nothing from elsewhere, nothing blocked.
    problems.push(...(await page.evaluate(() => window.pastalTest.blocked)));
    expect(problems).toEqual([]);
  }
});

export { expect };
