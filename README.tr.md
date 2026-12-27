<div align="center">

<img src="assets/logo/logo.svg" width="112" alt="Errand API logosu">

<h1>Errand API</h1>

HTTP isteklerini düz metin dosyalarında tutan, sırayla gönderen ve yanıtlarını denetleyen araç. Komut satırında ve pencerede çalışır.

[Web sitesi](https://errand-api.nafru.com/) | [İndirme](https://github.com/0furkancolak/errand-api/releases/latest) | [Sponsor](https://github.com/sponsors/nafrucom)

[English](README.md) | Türkçe | [Deutsch](README.de.md)

[![Son sürüm](https://img.shields.io/github/v/release/0furkancolak/errand-api?label=s%C3%BCr%C3%BCm)](https://github.com/0furkancolak/errand-api/releases/latest)
[![CI durumu](https://github.com/0furkancolak/errand-api/actions/workflows/ci.yml/badge.svg)](https://github.com/0furkancolak/errand-api/actions/workflows/ci.yml)
[![Lisans: Apache-2.0](https://img.shields.io/badge/lisans-Apache--2.0-blue)](LICENSE)

</div>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/ekran-koyu.png">
  <source media="(prefers-color-scheme: light)" srcset="docs/ekran.png">
  <img src="docs/ekran.png" alt="Errand API penceresi: solda klasörlere ayrılmış kayıtlı istekler, sağda list-orders isteği, altında 200 OK yanıtı, geçen üç denetim ve ağaç olarak JSON">
</picture>

## API istekleriniz bir uygulamada kilitli

İstekleri grafik bir istemcide toplarsınız. Bir süre sonra hesap açmanız istenir, koleksiyon koddan ayrı yaşar ve API değişince kimse onu güncellemez. curl tek istek için iyidir, ama girişten alınan token'ı sonraki isteğe taşımak elle yapılır.

Errand API her isteği okunabilir bir TOML dosyası olarak saklar. Dosyalar reponuzda durabilir ve kod incelemesinde görünür. Bir klasör baştan sona çalıştırılabilir, yanıttan alınan değer sonraki isteğe taşınır ve gelen yanıt denetlenir. Bu CI'da da çalışır. Hesap yoktur, istekler yalnızca sizin yazdığınız adreslere gider.

## Özellikler

- **Değişkenler.** `{{base_url}}` gibi adlar istek gönderilirken ortam dosyasından doldurulur. Eksik olan, hatada adıyla yazar.
- **Zincirler.** `--capture 'token = json $.token'` bir yanıttaki değeri sonraki isteğe verir.
- **Denetimler.** `status 200`, `time < 500` veya `json $.total == 3`. Biri tutmazsa çıkış kodu 0 dışındadır.
- **İçe ve dışa aktarma.** curl komutlarını, OpenAPI 3 ve Postman 2 dosyalarını okur. curl, JavaScript (fetch), Python ve Rust kodu yazar.
- **API'lerin istedikleri.** Bearer, Basic ve API anahtarıyla giriş, GraphQL, dosya yükleme, çerezler, yönlendirme ve sıkıştırılmış yanıtlar.
- **Geçmiş.** Son yanıtları saklar, bildiği gizli değerleri maskeler ve iki yanıtı karşılaştırır.
- **Ayarlanabilen sınırlar.** Zaman aşımı ve en büyük yanıt boyutu, varsayılan olarak 30 saniye ve 10 MiB.
- **Pencere.** Aynı dosyaları JSON ağacı, süre dökümü, açık ve koyu tema ile gösterir.

## Kurulum

Bütün paketler pencereyi ve `errand-api` komutunu içerir.

### macOS

[Homebrew](https://brew.sh) ile. Mac paketi Apple Silicon ve Intel işlemcide çalışır.

```sh
brew install --cask 0furkancolak/tap/errand-api
```

### Windows

[Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install errand-api
```

### Kurulum dosyaları

[Son sürümün sayfasında](https://github.com/0furkancolak/errand-api/releases/latest) Mac için `.dmg`, Windows için `-setup.exe`, Debian ve Ubuntu için `.deb`, diğer Linux sistemleri için `.tar.gz` bulunur. Mac paketi imzalı ve Apple onaylıdır. Windows dosyası imzasızdır, bu yüzden Windows açılışta uyarır.

### Kaynaktan derleme

Güncel kararlı Rust (1.101 ile denendi) ve bir C derleyicisi gerekir:

```sh
git clone https://github.com/0furkancolak/errand-api
cd errand-api
cargo install --locked --path .                  # yalnızca komut satırı
cargo install --locked --features gui --path .   # pencereyle birlikte
```

Linux'ta pencere için gereken paketler [ayrıntılı kullanım sayfasındadır](docs/usage.tr.md#paketler).

## Hızlı başlangıç

Değişkenler `~/.config/errand-api/default.env` dosyasında durur, Windows'ta `%APPDATA%\errand-api\default.env`:

```
base_url=http://127.0.0.1:8000
password=demo-password
```

Ardından iki istek kaydedilip sırayla çalıştırılabilir:

```sh
errand-api save orders/sign-in '{{base_url}}/login' -d '{"password": "{{password|json}}"}' \
    --order 1 --capture 'token = json $.token' --expect 'status 200'
errand-api save orders/list '{{base_url}}/orders' --auth 'bearer {{token}}' \
    --order 2 --expect 'json $.total == 3'
errand-api run orders                       # klasörü gönderir ve yanıtları denetler
errand-api history orders/list              # saklanan yanıtlar
errand-api export orders/list --as python   # istek, Python kodu olarak
errand-api gui                              # aynı istekler pencerede
```

Tırnaklar macOS ve Linux kabuklarına göredir. `cmd.exe` ve Windows PowerShell 5'te gövde `--body-file` ile dosyadan okunabilir. Pencerede `Cmd+L` üstteki alana geçer, `Cmd+Enter` gönderir, `Cmd+S` kaydeder (Linux ve Windows'ta `Ctrl`). `errand-api help` bütün komutları listeler.

## Sınırlar

- **Diskteki hiçbir şey şifreli değildir.** Ortam dosyalarını, istek dosyalarını ve adlı oturumları, dosyalarınızı okuyabilen herkes okuyabilir. Doğrudan `-H` veya `-d` ile yazılan gizli değer kabuk geçmişine de girer. Bunun yerine değişken kullanılabilir.
- **Maskeleme yalnızca programın tanıyabildiği gizli değerleri kapsar.** Yanıt gövdesi olduğu gibi görünür. `--no-history` hiçbir şey saklamaz, `errand-api history --clear` geçmişi siler.
- Windows'ta dosyalar bulundukları klasörün izinlerini alır. Profilinizin dışındaki bir klasör başkalarına açık olabilir.
- HTTP/2, WebSocket, OAuth akışı ve betik desteği yoktur. Swagger 2 dosyaları içe aktarılmaz.
- macOS 27.3 üzerinde, Apple M4 ile denendi. Pano, fare tıklaması, Anahtar Zinciri'nde güvenilen sertifika, gerçek bir Intel Mac ve eski macOS sürümleri denenmedi.
- **Windows'ta henüz kimse elle kullanmadı.** HTTPS, dosya seçme penceresi ve pano orada denenmedi.
- Pencerenin bugünkü görünümü Linux'ta denenmedi, Wayland hiç denenmedi. Vekil sunucuyla deneme yapılmadı.

[Sınırların tamamı](docs/usage.tr.md#sınırlar)

## Belgeler

- [Ayrıntılı kullanım](docs/usage.tr.md): bütün komutlar ve seçenekler, dosya biçimi, maskeleme ve bütün sınırlar
- [Değişiklikler](CHANGELOG.md) (İngilizce)

## Katkı

Hatalar ve öneriler için [issue sayfasını](https://github.com/0furkancolak/errand-api/issues) kullanabilirsiniz. Testleri `cargo test` çalıştırır. Güvenlik sorunları herkese açık issue olarak yazılmamalıdır. Özel bildirimin yolu [SECURITY.md](SECURITY.md) dosyasındadır.

## Destek

Errand API işinize yarıyorsa [GitHub Sponsors](https://github.com/sponsors/nafrucom) üzerinden destek olabilirsiniz. Destek olsanız da olmasanız da bütün özellikler ücretsiz kalır. Diğer konular için [Nafru iletişim sayfasını](https://nafru.com/tr/iletisim) kullanabilirsiniz.

## Lisans

[Apache-2.0](LICENSE). Programın içindeki yazılımların lisansları [THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır.
