/** Names of colours that can be shown. Others are only written. */
const DYES: readonly (readonly [string, readonly string[]])[] = [
  ['#FFFFFF', ['beyaz', 'white']],
  ['#F4EBD9', ['ekru', 'krem', 'ecru', 'cream']],
  ['#D8C3A5', ['bej', 'beige']],
  ['#1B1D22', ['siyah', 'black']],
  ['#5B626C', ['antrasit', 'füme', 'anthracite', 'charcoal']],
  ['#A9B0B8', ['gri', 'grey', 'gray']],
  ['#1D2F5E', ['lacivert', 'navy']],
  ['#9CC7EA', ['açık mavi', 'light blue']],
  ['#2F6FC4', ['mavi', 'blue']],
  ['#1E7F5C', ['yeşil', 'green']],
  ['#5F6B2E', ['haki', 'khaki', 'olive']],
  ['#C22F35', ['kırmızı', 'red']],
  ['#6E1F33', ['bordo', 'burgundy']],
  ['#F0A9BE', ['pembe', 'pink']],
  ['#6B3FA0', ['mor', 'purple']],
  ['#F2C230', ['sarı', 'yellow']],
  ['#E07A2C', ['turuncu', 'orange']],
  ['#6F4A2F', ['kahverengi', 'brown']]
];

export function dyeOf(name: string): string | null {
  const wanted = name.trim().toLocaleLowerCase('tr');
  const plain = name.trim().toLowerCase();
  const entry = DYES.find(([, names]) => names.includes(wanted) || names.includes(plain));
  return entry?.[0] ?? null;
}

/** Whether white text is easier to read on this colour than ink. */
export function isDark(hex: string): boolean {
  const channel = (at: number): number => {
    const value = parseInt(hex.slice(at, at + 2), 16) / 255;
    return value <= 0.04045 ? value / 12.92 : ((value + 0.055) / 1.055) ** 2.4;
  };
  const light = 0.2126 * channel(1) + 0.7152 * channel(3) + 0.0722 * channel(5);
  return light < 0.2;
}
