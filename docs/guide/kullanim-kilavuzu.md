# PASTAL kullanım kılavuzu

PASTAL, konfeksiyon atölyesi için çevrimdışı bir masaüstü programıdır. DXF kalıp dosyasını okur, siparişin nasıl kesileceğini hesaplar, parçaları kumaşa yerleştirir ve pastalı 1:1 ölçekte dosyaya verir. Dosyaların bilgisayarında kalır, program internete bağlanmaz.

## Kurulum

1. Sürüm sayfasından `PASTAL_..._x64-setup.exe` dosyasını indir ve çalıştır. Yönetici izni gerekmez, program yalnızca senin hesabına kurulur.
2. Kurulum dosyası dijital imza taşımaz. Windows bu yüzden “Bilinmeyen yayımcı” uyarısı gösterir. Dosyanın bozulmadan indiğini, sürüm sayfasındaki `SHA256SUMS.txt` ile karşılaştırabilirsin. PowerShell komutu: `Get-FileHash .\PASTAL_..._x64-setup.exe`
3. Program WebView2 bileşenini kullanır. Windows 11’de hazır gelir. Eski bir Windows’ta yoksa kurulum onu indirir; internet yalnızca o an gerekir.

Siparişler `%LOCALAPPDATA%\app.pastal.desktop\orders` klasöründe, sipariş başına bir dosya olarak durur. Yedek almak için program kapalıyken bu klasörü kopyala.

## 1. Kalıplar

**DXF aç** düğmesine bas ya da dosyayı pencereye bırak. Program AAMA ve ASTM biçimindeki DXF dosyalarını okur.

Dosyada belirsiz bir şey varsa program tahmin etmez, sorar:

| Soru | Neden önemli |
|---|---|
| Birim | Milimetre ile inç karışırsa bütün parçalar yanlış boyda olur. |
| İplik yönü | Yanlış yön, dikilen parçanın dönmesine yol açar. |
| Kapanmayan çizgi | Açıklığın düz bir çizgiyle kapatılıp kapatılmayacağına sen karar verirsin. |
| Adet | Bir giyside kaç tane olduğu dosyada yazmıyorsa sorulur. |
| Bilinmeyen katman | Çizgilerin iç çizgi mi, iç kesim mi olduğuna, yoksa yok sayılacağına sen karar verirsin. |

Sorular bitince **Ne okundu, ne değişti** bölümünde onarılan, varsayılan ve dışarıda kalan her şey listelenir. **Ayarla** ile bir parçanın kurallarını değiştirebilirsin: pastala girip girmeyeceğini, ipliğe dik konup konamayacağını, en çok ne kadar eğilebileceğini, desene oturup oturmayacağını.

Dosyada astar ve tela da varsa başlangıçta yalnızca en çok parçası olan malzeme pastala alınır. Ötekileri **Ayarla** ile ekleyebilirsin.

## 2. Kumaş

- **Açık en** ve **kullanılır en:** Aradaki fark iki kenara eşit bölünür, oraya parça konmaz.
- **Hav yönü:** Tek yönde bütün parçalar aynı yöne bakar. “Giysi içinde tek yön” yalnızca aynı giysinin parçalarını birbirine bağlar.
- **Çizgi ve ekose:** Desenin tekrar ölçüsünü yaz. Desene oturan parçalar aynı giyside aynı yere denk gelir.
- **Çekme:** Yüzdeyi yaz, parçalar o kadar büyütülür.
- **Serim şekli:** Yüz yüze serimde sağ ve sol parça birlikte çıkar. Tüp kumaş hep yüz yüze yatar.
- **Parça arası:** Bıçağın iki parça arasında istediği en az boşluk.
- **Hata işaretle:** Kumaşta hatalı yere tıkla ya da yerini yaz. Oraya parça konmaz. Astar gibi hatanın önemli olmadığı bir parça için **Ayarla** altında “Kumaş hatasının üstüne gelebilir” seçilebilir.

## 3. Kesim planı

Beden ve renge göre adetleri yaz. Bir hesap tablosundan kopyalayıp yapıştırabilirsin. Sağda kesimhanenin sınırlarını gir: en uzun pastal, en çok kat, pastalda en çok giysi, kat başına uç payı, fazla ve eksik kesim izni.

**Bir serimin bedeli**, bir serimi azaltmak için göze aldığın kumaştır. Büyütürsen plan daha az serimle ama biraz daha çok kumaşla çıkar.

**Planı hesapla**, asortileri gerçekten yerleştirerek dener ve en çok üç plan gösterir. Plan “kanıtlandı” diyorsa, bu pastal boylarıyla daha iyi plan yoktur. “Kanıtlanmadı” diyorsa daha iyisi olabilir.

Sonradan kalıp, kumaş, adet ya da sınır değişirse plan **eski** olarak işaretlenir. Yeniden hesaplamadan çıktı alınamaz.

## 4. Pastal

**Aramayı başlat** pastalı kısaltmaya çalışır. İstediğin an durdurabilirsin; bulunan en kısa yerleşim kurallara göre denetlenir ve kalır.

Elle düzeltirken:

| Tuş | İş |
|---|---|
| Sürükle | Parçayı taşır, komşusuna hafif değerse 12 mm’ye kadar kaydırıp ayırır |
| Ok tuşları | 1 mm |
| Shift + ok | 0,1 mm |
| Ctrl + ok | Dayanana dek iter |
| R | Parçanın sonraki izinli yönü |
| 0 | Eğik parçayı düzeltir |
| L | Kilitler ya da kilidi açar |
| Backspace | Parçayı eski yerine koyar |
| Ctrl + Z, Ctrl + Y | Geri alır, yineler |
| Tab, Shift + Tab | Sonraki ve önceki parça |
| Escape | Seçimi bırakır |
| F, +, - | Tümünü gösterir, yakınlaşır, uzaklaşır |
| Page Up, Page Down | Pastal boyunca kaydırır |

Her taşımada bütün kurallar yeniden denetlenir. İhlal eden parça kırmızı olur, ne kadar aştığı altta yazar. Beğendiğin parçaları **Kilitle**, sonra **Yeniden ara**: kilitliler yerinde kalır, ötekiler çevrelerine dizilir.

## 5. Çıktı

Çıktı yalnızca bütün pastallar geçerliyken açılır.

- **A3 yazıcı ya da A4 yazıcı:** Pastal sayfalara bölünür. Komşu sayfalar 1 cm üst üste biner. Köşe işaretlerini üst üste getirip yapıştır; her sayfanın altında adı ve komşusu yazar.
- **Geniş yazıcı:** Kumaş eninde rulo kağıt için PDF. 5 metreden uzun pastal birkaç sayfaya bölünür.
- **Rulo plotter:** HPGL dosyası. Kalem, hız, sıfır noktası ve kağıt ilerletme ayarlanabilir. Plotter’ın kendi harfleri kullanıldığı için ş, ğ, ı gibi harfler s, g, i olarak çıkar.

Önizleme, kaydedilecek dosyanın kendisinden çizilir.

### Önce kareyi ölç

Program dosyayı 1:1 hazırlar ama yazıcının küçültüp küçültmediğini göremez.

1. PDF’in yalnızca ilk sayfasını bas. Yazıcı penceresinde “Gerçek boyut” ya da “%100” seçili, “Sayfaya sığdır” kapalı olsun.
2. Karenin kenarını cetvelle ölç ve **Ölçtüğün kenar** alanına yaz. 100 mm olmalı. Program, fark varsa parçaların ne kadar küçük ya da büyük çıkacağını söyler.
3. Değilse gerisini basma, önce yazıcı ayarını düzelt. Yoksa parçalar da aynı oranda yanlış kesilir.

Plotter dosyasında bu kare yoktur. Ekran, çizimin boyunun ve eninin kaç olması gerektiğini yazar. Kesmeden önce ikisini de ölç.

### Kumaş raporu

Renk renk ve pastal pastal ne kadar kumaş gerektiğini, giysi başına düşeni ve fireyi gösterir. PDF ya da hesap tablosu için CSV olarak kaydedebilirsin.

## Kayıt ve geri dönme

Kaydet düğmesine basman gerekmez, değişiklikler yaklaşık bir saniye içinde kaydedilir. Program ya da bilgisayar kapanırsa açılışta kaldığın yerden sürdürebilirsin. Büyük adımlardan önce ayrıca bir ara kayıt tutulur, son 20 tanesine dönülebilir.

## Bilinen sınırlar

- DXF okuyucu, standarda göre üretilmiş örnek dosyalarla sınandı. Gerçek bir müşteri dosyasıyla henüz denenmedi. İlk kullanımda birkaç parçanın ölçüsünü elle karşılaştır.
- Plotter çıktısı gerçek bir plotter’da denenmedi.
- DWG ve ikili DXF okunmaz. Kalıp programından metin biçiminde (ASCII) DXF al.
- Program kumaşın gerçek enini ölçmez. Pastaldan önce topun enini kontrol et.
