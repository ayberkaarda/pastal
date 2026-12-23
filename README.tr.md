# PASTAL

**Konfeksiyon atölyeleri için çevrimdışı masaüstü programı. Kalıp dosyasını okur, kesimi planlar, parçaları kumaşa az fireyle yerleştirir ve pastalı gerçek ölçüsünde bastırır.**

[English](README.md) | Türkçe

![Pastal düzenleyicide, bir parça seçili](docs/images/marker-tr.png)

## Ne yapar

1. **AAMA ve ASTM kalıp dosyalarını (DXF) okur.** Dosyada eksik olanı tahmin etmez, sorar: birim, iplik yönü, adet, kapanmayan çizgi, bilinmeyen katman. Yaptığı her onarımı listeler.
2. **Kumaşın kurallarına uyar.** Hav yönü, çizgi ve ekose, çekme, kumaş hatası, yüz yüze serim, her parça için eğilme sınırı.
3. **Kesimi planlar.** Bedenleri ve renkleri tamsayılı programlamayla serimlere böler; pastal boyları gerçekten yerleştirilerek ölçülür. Planın bu boylarla en iyisi olduğu kanıtlandıysa söyler.
4. **Yerleştirir.** Arama bize ait, çarpışma denetimi `jagua-rs` ile yapılır. sparrow ile karşılaştırması, sparrow'un daha iyi olduğu örneklerle birlikte [ölçümlerde](docs/benchmarks.md).
5. **Her pastalı denetler.** [Bağımsız doğrulayıcı](docs/domain/geometry.md) tamsayılarla çalışır ve aramayla kod paylaşmaz. Yalnızca onun kabul ettiği pastal bastırılabilir.
6. **Elle düzeltmeye izin verir.** Fareyle ya da klavyeyle taşı, parçaları kilitle, çevresini yeniden arat.
7. **Gerçek ölçüde çıktı verir.** A4, A3, rulo ya da plotter için HPGL; kumaş raporu PDF ve CSV olarak. Önizleme bitmiş dosyanın kendisinden çizilir.

![Sayfalara bölünmüş pastal](docs/images/print-tr.png)

![Siparişin kumaş raporu](docs/images/report-tr.png)

## Kurulum

Windows kurulum dosyası [sürümler sayfasında](https://github.com/ayberkaarda/pastal/releases). Dosya imzalı değildir, bu yüzden Windows bilinmeyen yayımcı uyarısı verir; sağlaması `SHA256SUMS.txt` içindedir. Nasıl kullanılacağı [kılavuzda](docs/guide/kullanim-kilavuzu.md).

## Bilinen sınırlar

- Kalıp okuyucu, biçimin yayımlanmış açıklamalarına göre bu proje için yazılmış örnek dosyalarla sınandı, gerçek müşteri dosyalarıyla değil.
- Plotter dosyaları geri okunup karşılaştırıldı ama gerçek bir plotter'da çizilmedi.
- Program, yazıcının sayfayı küçültüp küçültmediğini bilemez. İlk sayfada ölçmek için 100 mm'lik bir kare vardır.
- Linux ve macOS için kurulum dosyası yok. Testler Linux'ta da çalışır.

## Gerekenler

- Rust (sabitlenmiş sürümü ilk kullanımda `rustup` kurar)
- Node.js 26.15.1 ve pnpm 12.30.1
- `just` ve `cargo-deny` 0.22.3
- WebView2 bulunan Windows ya da Tauri'nin istediği paketlerin kurulu olduğu Linux

## Komutlar

```sh
just setup    # arayüz paketlerini kurar
just check    # CI'ın denetlediği her şey
just smoke    # uygulamayı derler, açılışını gizli pencereyle dener
just package  # Windows kurulum dosyasını üretir
```

## Lisans

Apache-2.0, bkz. [LICENSE](LICENSE). Uygulamadaki yazı tipleri SIL Open Font License 1.1 ile lisanslıdır.
