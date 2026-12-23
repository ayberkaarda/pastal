# PASTAL

**Konfeksiyon atölyeleri için çevrimdışı masaüstü programı: kalıp dosyalarını okumak, kesimi planlamak ve parçaları kumaşa en az fireyle yerleştirmek üzere geliştiriliyor.**

[English](README.md) | Türkçe

> **Durum.** Masaüstü kabuğu ile geometri çekirdeği, bağımsız pastal doğrulayıcısı ve DXF kalıp okuyucusu hazır. Kesim planı ve yerleştirme henüz yok.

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
```

## Lisans

Apache-2.0, bkz. [LICENSE](LICENSE). Uygulamadaki yazı tipleri SIL Open Font License 1.1 ile lisanslıdır.
