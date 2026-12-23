<div align="center">

# PASTAL

**Konfeksiyon atölyeleri için çevrimdışı masaüstü programı: kalıp dosyasını okur, kesimi planlar, parçaları kumaşa az fireyle yerleştirir ve pastalı gerçek ölçüsünde çıktıya hazırlar. Bağımsız doğrulayıcının kabul etmediği hiçbir pastal programdan çıkmaz.**

[English](README.md) | Türkçe

[![CI](https://github.com/ayberkaarda/pastal/actions/workflows/ci.yml/badge.svg)](https://github.com/ayberkaarda/pastal/actions/workflows/ci.yml)
[![Release](https://img.shields.io/github/v/release/ayberkaarda/pastal)](https://github.com/ayberkaarda/pastal/releases/latest)
[![License: Apache-2.0](https://img.shields.io/badge/license-Apache--2.0-blue.svg)](LICENSE)

<img src="docs/images/app/tr/05-search.png" alt="PASTAL pastalı kısaltıyor: 146 cm enindeki kumaşta M, L ve XXL bedenlerinden 48 parça, verim %89,3, boy 3,32 m; sarı bant başlangıçtan beri 16,9 cm kısaldığını, grafik boyun zamanla değişimini gösteriyor" width="900">

</div>

> **Sürüm 1.0.0.** Aşağıdakilerin hepsi çalışıyor, Windows için kurulum dosyası var. Üç şey gerçek hayatta henüz denenmedi: bir müşterinin kalıp dosyası (test dosyaları yapay), gerçek bir plotter ve kağıda baskı. Bkz. [Bilinen sınırlar](#bilinen-sınırlar).

**Öne çıkanlar:**

- **Arama kendi işine not vermez.** Arama, sadeleştirilmiş çizgilerle ve ondalıklı sayılarla çalışır. Doğrulayıcı özgün çizgileri tam mikrometreyle, kesin tamsayı testleriyle ölçer ve aramayla kod paylaşmaz. `ValidMarker` türünü yalnızca o üretebilir, çıktı kodu da yalnızca bu türü kabul eder. Denetlenmemiş bir pastalı yanlışlıkla dışa aktaran kod derlenmez ([Geometri ve doğrulayıcı](docs/domain/geometry.md)).
- **Önizleme, dosyanın kendisidir.** Önce PDF ya da HPGL dosyası üretilir. Ekrandaki görüntü o dosyadan okunur ve aynı baytlar kaydedilir. Arada pastal değişirse eski dosya reddedilir ([ADR-0009](docs/adr/0009-output-files.md)).
- **Kalıp dosyasındaki hiçbir şey sessizce kaybolmaz.** Hazır bir DXF kütüphanesi bozuk çizgileri haber vermeden atıyordu, bu yüzden okuyucu burada yazıldı. Her onarım ve varsayım listelenir; dosyada eksik olan sorulur: birim, iplik yönü, adet, açıklık, bilinmeyen katman ([ADR-0006](docs/adr/0006-own-dxf-reader.md), [DXF kalıpları](docs/formats/dxf.md)).
- **Yayımlanmış bir çözücüyle, kaybettikleri de gösterilerek karşılaştırıldı.** Aynı iş parçacığı sayısı ve 10 saniyelik denemelerle ortanca boy, on iki örneğin dokuzunda [sparrow](https://github.com/JeroenGar/sparrow)'dan kısa, üçünde uzun ([Ölçümler](#ölçümler)).
- **Plan gerçek boylarla yapılır, kanıt durumu söylenir.** Bitmiş plandaki her boy tahmin değildir, gerçekten yerleştirilmiş bir pastaldan gelir. Küçük siparişler kesin çözülür, büyüklerde arama yapılır; ekran planın kanıtlanıp kanıtlanmadığını yazar ([ADR-0007](docs/adr/0007-cut-planning-search.md)).
- **Aynı girdi, aynı pastal.** Hamle sayısıyla sınırlanan bir arama aynı platformda yalnızca girdiye, tohuma ve sürüme bağlıdır; iş parçacığı sayısı ya da hızı sonucu değiştirmez. Süreyle sınırlanan aramalarda program bunun aynen yinelenmeyeceğini söyler ([ADR-0004](docs/adr/0004-determinism.md)).
- **İşin ortasında kapatıldı.** Bir test, pastal düzenlenirken süreci öldürür ve yeniden açılışta kayıtlı durumun yarım değil, bütün olarak geldiğini denetler.
- **Ağ bağlantısı yok.** Hesap, telemetri ya da güncelleme denetimi yok. İçerik güvenlik politikası yalnızca programın kendisine izin verir, arayüz dosya okuyup yazamaz; bu değişirse testler düşer ([ADR-0005](docs/adr/0005-desktop-only.md)).

## Demo

<img src="docs/images/app/demo.webp" alt="PASTAL kaydı: kalıp dosyası açılır, adetler girilir, üç serimlik plan yapılır, arama ilk pastalı 3,56 metreden 3,46 metreye indirir, sürüklenen parça üst üste bindiği için kırmızı olur, taşıma geri alınır ve pastal sayfalara bölünür" width="900">

Gerçek arayüzden, arkasında gerçek komutlarla, görünmez bir tarayıcıda kaydedildi. Plan beklemesi bu denemede 10,5 saniyeydi, kayıtta yaklaşık 2 saniyeye kısaltıldı. Gerisi kendi hızında.

## Özellikler

- **Kalıp okuma.** AAMA ve ASTM dosyaları (ASCII DXF): bütün bedenler, çıtlar, delikler, iç çizgiler, aynalanan yarım parçalar ve Türkçe kod sayfaları. Eksik olan, tek tek sorulur.
- **Kumaş.** Kullanılır en, hav yönü, tekrar ölçüsüyle çizgi ve ekose, çekme, hata, yüz yukarı, yüz yüze ve tüp serim, bıçağın istediği boşluk.
- **Parça kuralları.** İplik yönü, enine konabilme, eğilme sınırı, desene oturma, hatanın önemli olup olmadığı.
- **Kesim planı.** Beden ve renkler tabloya yazılır ya da hesap tablosundan yapıştırılır. Masa boyu, kat ve pastaldaki giysi sayısı sınırlanır. En çok üç plan karşılaştırılır.
- **Yerleştirme.** Bütün çekirdekleri kullanır, istendiği an durdurulur ve en iyi pastalı saklar.
- **Elle düzeltme.** Fareyle ya da klavyeyle taşıma, döndürme, dayanana dek itme, kilitleme, geri alma ve kilitlilerin çevresini yeniden arama. Her taşımada bütün kurallar denetlenir, ihlal ölçüsüyle gösterilir.
- **Çıktı.** Üst üste binen ve köşe işaretli A4 ve A3 sayfalar, geniş yazıcı için PDF, kalem, hız, sıfır noktası ve adım ayarlı HPGL. PDF'in ilk sayfasında ölçmek için 100 mm'lik kare vardır.
- **Kumaş raporu.** Renk renk ve serim serim metraj, giysi başına kumaş ve fire; PDF ve CSV.
- **Türkçe ve İngilizce**, ikisi de eksiksiz. Klavyeyle kullanılabilir, erişilebilirlik tarayıcı testlerinde axe ile denetlenir.

Kapsam dışı: kalıp çizimi ve serileme, kesim makinesi denetimi, web sürümü ve hesap isteyen her şey.

## Mimari

```mermaid
flowchart LR
  UI["Arayüz<br/>Svelte + TypeScript"]
  subgraph App["Masaüstü programı (Tauri)"]
    CMD["Komutlar ve olaylar<br/>app/src-tauri"]
    PRJ["Açık sipariş<br/>pastal-project"]
  end
  IO["Dosyalar<br/>pastal-io"]
  PLAN["Kesim planlayıcı<br/>pastal-planner"]
  SOLVE["Yerleştirme araması<br/>pastal-solver + jagua-rs"]
  VAL{{"Doğrulayıcı<br/>pastal-geom"}}
  DB[("SQLite<br/>pastal-store")]
  OUT["PDF, HPGL, CSV"]

  UI <-- "komutlar, olaylar" --> CMD --> PRJ
  IO -- "DXF" --> PRJ
  PRJ --> PLAN
  PRJ --> SOLVE
  PLAN -. "gerçek pastal boyları" .-> SOLVE
  SOLVE -- "aday" --> VAL
  PRJ -- "her düzeltme" --> VAL
  VAL -- "ValidMarker" --> OUT
  PRJ <--> DB
```

Arayüzde iş kuralı yoktur: her değişiklik siparişin ya da pastalın tamamını geri verir. Çekirdek penceresiz çalışır, testlerin çoğu da böyle yapılır ([ADR-0008](docs/adr/0008-work-without-a-window.md)).

**Kritik yol: ara, denetle, düzelt, çıktı al**

```mermaid
sequenceDiagram
  participant U as Arayüz
  participant S as Arama
  participant V as Doğrulayıcı
  participant F as Dosya yazıcı
  U->>S: başlat, süre sınırıyla
  loop durdurulana ya da süre bitene dek
    S-->>U: daha kısa pastal (önizleme)
  end
  U->>S: dur
  S->>V: en iyi pastal
  V-->>U: geçerli pastal ya da hata
  U->>V: parçayı taşı
  V-->>U: ihlaller, ölçüleriyle
  U->>F: dosyayı hazırla
  V->>F: ValidMarker
  F-->>U: sayfalar, bitmiş dosyadan çizilir
```

Arama dışında her yerde uzunluklar `i64` mikrometredir ([ADR-0003](docs/adr/0003-integer-micrometres.md)). Bütün komutlar ve olaylar [docs/architecture.md](docs/architecture.md) içinde.

## Ekran görüntüleri

Gerçek arayüzden, görünmez tarayıcıda, beş bedenli yapay bir gömlekle alındı. Parça adları kalıp dosyasından gelir.

### Tahmin yerine soru

Dosyada bu parçanın iplik çizgisi yok. Kesik çizgi, cevabın ne anlama geldiğini gösterir.

![Bir cebin iplik yönü sorusu ve üç cevap](docs/images/app/tr/01-question.png)

### Kalıplar

Bütün parçalar bedenleri, adetleri ve kurallarıyla; yanında neyin okunduğu, onarıldığı ya da dışarıda kaldığı.

![Beş bedende sekiz kalıbın listesi](docs/images/app/tr/02-patterns.png)

### Kumaş

Hav yönü, tekrar ölçüsüyle ekose ve hiçbir parçanın değemeyeceği bir hata.

![Tek yön havlı ekose kumaş ve işaretli hata](docs/images/app/tr/03-cloth.png)

### Kesim planı

Üç renkte 615 giysi beş serimde kesiliyor. Yanında, bir serim fazlayla daha az kumaş isteyen plan var.

![Beş serimlik kesim planı ve seçenekleri](docs/images/app/tr/04-plan.png)

### Elle düzeltme

5° eğilen kol iplik kuralını bozuyor ve komşularına biniyor. Bu hâliyle çıktı alınamaz.

![Kırmızı parça ve ihlaller](docs/images/app/tr/06-edit.png)

### Baskı

A3 sayfalara bölünmüş pastal, dosyadaki hâliyle bir sayfa ve ölçülecek kare.

![32 A3 sayfaya bölünmüş pastal](docs/images/app/tr/07-print.png)

### Plotter

Çizgiler HPGL dosyasından geri okunur.

![Plotter çizimi ve yakından görünüşü](docs/images/app/tr/08-plotter.png)

### Kumaş raporu

Sipariş ne kadar kumaş ister ve kumaş nereye gider.

![Renk renk ve serim serim kumaş raporu](docs/images/app/tr/09-report.png)

## Teknoloji

| Bileşen | Yol | Kullanılan |
|---|---|---|
| Geometri ve doğrulayıcı | [`crates/pastal-geom`](crates/pastal-geom) | Rust 2024, tamsayı aritmetiği, çokgen kesişimi için `geo` |
| Yerleştirme | [`crates/pastal-solver`](crates/pastal-solver) | `jagua-rs` çarpışma motoru üstünde kendi aramamız, `rayon` |
| Planlama | [`crates/pastal-planner`](crates/pastal-planner) | Kesin plan için `microlp`, büyük siparişte benzetimli tavlama |
| Dosyalar | [`crates/pastal-io`](crates/pastal-io) | Kendi DXF okuyucumuz ve HPGL yazıcımız, PDF için `krilla`, önizleme için `hayro` |
| Kayıt | [`crates/pastal-store`](crates/pastal-store) | SQLite, sipariş başına bir dosya |
| Masaüstü | [`app/src-tauri`](app/src-tauri) | Tauri 2, WebView2 |
| Arayüz | [`app/src`](app/src) | Svelte 5, SvelteKit, TypeScript, Tailwind CSS, Canvas 2D; türler `ts-rs` ile Rust'tan üretilir |
| Testler | | `proptest`, `insta`, `criterion`, `cargo-fuzz`, Vitest, Playwright, axe |

## Hızlı başlangıç

**Kullanmak için** [sürümler sayfasından](https://github.com/ayberkaarda/pastal/releases/latest) `PASTAL_1.0.0_x64-setup.exe` dosyasını indir. Yönetici izni istemez, yalnızca senin hesabına kurulur. Dosya imzalı değildir, bu yüzden Windows bilinmeyen yayımcı uyarısı verir. `SHA256SUMS.txt` ile karşılaştır:

```powershell
Get-FileHash .\PASTAL_1.0.0_x64-setup.exe
```

Elinde kalıp yoksa [`fixtures/dxf/shirt-five-sizes.dxf`](fixtures/dxf/shirt-five-sizes.dxf) dosyasıyla dene. Adım adım anlatım [kullanım kılavuzunda](docs/guide/kullanim-kilavuzu.md).

**Derlemek için** gerekenler: Rust (sabitlenmiş sürümü `rustup` kurar), Node.js 26.15.1, pnpm 12.30.1, `just`, `cargo-deny` 0.22.3 ve WebView2 bulunan Windows ya da Tauri'nin istediği paketlerin kurulu olduğu Linux.

```sh
git clone https://github.com/ayberkaarda/pastal.git
cd pastal
just setup      # arayüz paketlerini kurar
just smoke      # programı derler, açılışını gizli pencereyle dener
just package    # kurulum dosyasını üretir (Windows)
```

## Ölçümler

Beş tohumun ortanca şerit boyu, deneme başına 10 saniye, Ryzen 5 7600. sparrow üç iş parçacığı kullanır, adil karşılaştırma bu yüzden üç iş parçacığıyla yapıldı. Eksi fark, PASTAL'ın daha kısa olduğunu gösterir.

| Örnek | sparrow | PASTAL, 3 iş parçacığı | Fark |
|---|---:|---:|---:|
| albano | 10051,95 | 9979,37 | -%0,72 |
| dagli | 59,98 | 59,16 | -%1,37 |
| fu | 31,93 | 31,29 | -%1,99 |
| jakobs1 | 11,01 | 11,00 | -%0,06 |
| jakobs2 | 24,00 | 23,99 | -%0,04 |
| mao | 1762,11 | 1750,52 | -%0,66 |
| marques | 78,03 | 77,69 | -%0,43 |
| shapes0 | 60,56 | 60,00 | -%0,92 |
| shapes1 | 55,07 | 54,00 | -%1,93 |
| shirts | 62,17 | 62,25 | +%0,13 |
| swim | 5990,42 | 6015,26 | +%0,41 |
| trousers | 241,71 | 245,32 | +%1,50 |

Bu tablo PASTAL'ın sparrow'dan iyi olduğunu göstermez. En çok parçalı üç örnekte sparrow önde, daha uzun denemeler karşılaştırılmadı ve tohumlar arasında yüzde beşe varan fark var. Yöntem, öteki sayılar ve çekinceler [docs/benchmarks.md](docs/benchmarks.md) içinde.

## Testler

```sh
just check      # aşağıdakilerin hepsi
just rust       # biçim, clippy, birim, özellik ve iş akışı testleri
just ui         # arayüzün tür denetimi, lint ve birim testleri
just e2e        # gerçek komutlarla tarayıcı testleri, görünmez
just deny       # bütün paketlerin lisansı, güvenlik uyarıları ve kaynağı
```

Tarayıcı testleri uydurma cevaplarla çalışmaz: küçük bir köprü, sayfayı programdaki Rust komutlarının aynısına bağlar. 4173 numaralı port doluysa `PASTAL_PORT` ile değiştir.

## CI

- **rust:** Windows ve Linux'ta biçim, uyarıları hata sayan clippy ve bütün Rust testleri; Windows'ta ayrıca programın gizli pencereyle açılışı.
- **ui:** tür denetimi, lint, birim testleri, erişilebilirlik denetimli tarayıcı testleri.
- **supply-chain:** lisanslar, güvenlik uyarıları ve kaynaklar.
- **fuzz:** DXF okuyucuya 30, proje yükleyiciye 10 dakika rastgele dosya; her hafta ve bu bölümler değişince.
- **release:** kurulum dosyasını üretir, kurar, programı gizli açar, kaldırır ve sürüm etiketi için taslak hazırlar.

## Güvenlik

- **Kalıp ve proje dosyalarına güvenilmez.** Boyut ve sayılar sınırlıdır, bozuk değerler bildirilir, iki okuyucu da rastgele girdilerle sınanır.
- **Arayüz dosyalara erişemez.** Dosyalar sistemin penceresinde seçilir, arayüz yalnızca adını öğrenir.
- **Hesap tablosu formülleri etkisizleştirilir.** CSV raporundaki adlar başkalarının dosyasından gelir. Formüle benzeyen hücrelerin başına kesme işareti konur.
- **Lisanslar birlikte gelir.** Kurulum dosyası bütün paketlerin lisans bildirimlerini içerir.

## Proje durumu

| Faz | Kapsam | Durum |
|---|---|---|
| 0 | Çalışma alanı, masaüstü kabuğu, CI, yazı tipleri | Tamam |
| 1 | Geometri ve bağımsız doğrulayıcı | Tamam |
| 2 | Eksiksiz dökümle DXF okuma | Tamam |
| 3 | Yerleştirme araması ve ölçümler | Tamam |
| 4 | Kumaşın kuralları | Tamam |
| 5 | Kesim planı | Tamam |
| 6 | Siparişler, kurtarma, ekranlar ve pastal düzenleyici | Tamam |
| 7 | Çıktı, kumaş raporu, kurulum dosyası | Tamam |

### Bilinen sınırlar

- **Henüz gerçek bir kalıp dosyası okunmadı.** Okuyucu, biçimin herkese açık açıklamalarına göre bu proje için yazılmış dosyalarla sınandı. İlk kullanımda birkaç ölçüyü karşılaştır.
- **Plotter dosyaları geri okunup denetlendi ama gerçek bir plotter'da çizilmedi.**
- **Son ölçüyü yazıcı belirler.** Program, sürücünün sayfayı küçültüp küçültmediğini göremez. Ölçülecek kare bunun için var.
- **Büyük siparişlerin planı kanıtlanmış en iyi plan değildir.** Ekran bunu yazar.
- **Yalnızca ASCII DXF.** DWG ve ikili DXF, açıklamasıyla reddedilir.
- **Linux ve macOS için kurulum dosyası yok.** Linux yalnızca testlerde kullanılır.

## Proje yapısı

```text
pastal/
├── app/                   Arayüz (Svelte), tarayıcı testleri, betikler
│   └── src-tauri/         Masaüstü kabuğu: komutlar, pencereler, otomatik kayıt
├── crates/
│   ├── pastal-geom/       Mikrometre, dış çizgiler, doğrulayıcı
│   ├── pastal-model/      Kalıp, kumaş, sipariş, plan
│   ├── pastal-io/         DXF okuma; PDF, HPGL, CSV ve SVG yazma
│   ├── pastal-solver/     Yerleştirme araması
│   ├── pastal-planner/    Kesim planı
│   ├── pastal-store/      Sipariş başına bir SQLite dosyası
│   ├── pastal-project/    Açık sipariş üstündeki iş
│   └── pastal-cli/        Ölçümler için penceresiz çalıştırma
├── benches/               sparrow ile karşılaştırma
├── fixtures/              Yapay kalıp dosyaları
├── fuzz/                  Rastgele girdi testleri
└── docs/                  Mimari, kararlar, biçimler, ölçümler, kılavuz
```

## Belgeler

Kılavuz dışındaki belgeler İngilizcedir.

| Belge | İçerik |
|---|---|
| [docs/guide/kullanim-kilavuzu.md](docs/guide/kullanim-kilavuzu.md) | Kullanım kılavuzu, Türkçe |
| [docs/architecture.md](docs/architecture.md) | Paketler, bütün komutlar ve olaylar, koordinatlar |
| [docs/domain/geometry.md](docs/domain/geometry.md) | Geçerli pastal nedir, nasıl ölçülür |
| [docs/formats/dxf.md](docs/formats/dxf.md) | Kalıp dosyasının katmanları, yazıları ve onarımlar |
| [docs/benchmarks.md](docs/benchmarks.md) | Yöntem, sonuçlar, çekinceler |
| [docs/adr/](docs/adr/) | Kararlar: [0001](docs/adr/0001-rust-and-tauri.md) Rust ve Tauri, [0002](docs/adr/0002-jagua-rs.md) çarpışma motoru olarak jagua-rs, [0003](docs/adr/0003-integer-micrometres.md) tamsayı mikrometre, [0004](docs/adr/0004-determinism.md) aynı girdiye aynı sonuç, [0005](docs/adr/0005-desktop-only.md) yalnızca masaüstü, ağ yok, [0006](docs/adr/0006-own-dxf-reader.md) kendi DXF okuyucumuz, [0007](docs/adr/0007-cut-planning-search.md) kesim planlama, [0008](docs/adr/0008-work-without-a-window.md) penceresiz çalışan çekirdek, [0009](docs/adr/0009-output-files.md) çıktı dosyaları |
| [docs/DECISIONS.md](docs/DECISIONS.md), [docs/BACKLOG.md](docs/BACKLOG.md) | Küçük kararlar ve kapsam dışı fikirler |

## Lisans

Apache-2.0, bkz. [LICENSE](LICENSE). Uygulamadaki yazı tipleri SIL Open Font License 1.1 ile lisanslıdır.
