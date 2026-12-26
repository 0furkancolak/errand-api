<img src="assets/logo/logo.svg" width="96" alt="errand-api logosu">

# errand-api

[English](README.en.md)

HTTP isteklerini düz metin dosyalarında tutan, sırayla çalıştıran ve yanıtlarını denetleyen küçük bir araç. Komut
satırından veya isteğe bağlı pencereden kullanılabilir.

![Açık temada solda kayıtlı istekler, sağda seçili istek ve altında yanıtı](docs/ekran.png)

![Aynı pencere koyu temada](docs/ekran-koyu.png)

## Ne yapar

- İstekleri okunabilir TOML dosyalarına kaydeder; `orders/create` gibi adlarla klasörlere ayırır.
- `{{base_url}}` gibi değişkenleri bir ortam dosyasından doldurur. Tanımsız değişken, adını söyleyen bir hatadır.
  `{{ad|url}}` ve `{{ad|json}}` değeri adres veya JSON için güvenli biçimde yazar.
- Yanıttan değer alıp sonraki isteğe taşır, beklentileri denetler, bir klasörün tamamını sırayla çalıştırır.
- Durum kodunu, süre dökümünü, başlıkları ve girintili JSON'u gösterir.
- Son yanıtları gizli değerleri maskeleyerek saklar, ikisini karşılaştırır.
- Bearer, Basic ve API anahtarıyla giriş, GraphQL gövdesi ve isteğe bağlı oturum çerezleri vardır.
- `Authorization`, `Cookie` gibi gizli başlıkları `***` olarak yazar.
- Zaman aşımı ve en büyük yanıt boyutu ayarlanabilir.
- İstenirse yönlendirmeleri izler; gzip, deflate, brotli ve zstd yanıtları açar, dosya yükler (multipart).
- İsteği curl, JavaScript (fetch), Python veya Rust kodu olarak yazar.
- curl komutunu, OpenAPI 3 ve Postman 2 dosyalarını istek olarak kaydeder.

## Kurulum

**macOS**, [Homebrew](https://brew.sh) ile. Paket Apple Silicon ve Intel işlemcide çalışır:

```sh
brew install --cask 0furkancolak/tap/errand-api
```

**Linux** için paket Releases sayfasındadır.

**Windows**, [Scoop](https://scoop.sh) ile:

```powershell
scoop bucket add 0furkancolak https://github.com/0furkancolak/scoop-bucket
scoop install errand-api
```

Kurulum dosyaları [son sürümün sayfasında](https://github.com/0furkancolak/errand-api/releases/latest): Mac için `.dmg`, Windows için `-setup.exe`, Debian ve Ubuntu için `.deb`. Windows dosyası imzasız olduğu için ilk açılışta uyarı çıkar.

Paketler [Releases](https://github.com/0furkancolak/errand-api/releases) sayfasından elle de indirilebilir. Pencere bütün
paketlerde vardır.

- macOS (Apple Silicon ve Intel): `errand-api.app` dosyasını Uygulamalar klasörüne taşıyıp çift tıklayabilirsiniz;
  pencere açılır. Paket imzalı ve Apple onaylıdır. Yanındaki `errand-api` programı terminal içindir.
- Linux: `errand-api` programını `~/.local/bin` klasörüne, `share` klasörünün içindekileri `~/.local/share` klasörüne
  kopyalayabilirsiniz; program uygulama menüsünde görünür.
- Windows (x86_64): `.zip` içindeki `errand-api.exe` dosyasını `PATH` üzerindeki bir klasöre kopyalayabilirsiniz. Çift
  tıklayınca pencere açılır. Paket imzasızdır, elle indirilirse Windows ilk açılışta uyarır.

**Kaynaktan.** Güncel kararlı Rust (1.101 ile denendi; pencere için daha eskisi yetmeyebilir) ve bir C derleyicisi
gerekir (macOS'ta Xcode komut satırı araçları). Depo klasöründe:

```sh
cargo install --locked --path .                  # yalnızca komut satırı
cargo install --locked --features gui --path .   # pencereyle birlikte
```

Linux'ta pencereyi derlemek için `libxkbcommon-x11-dev`, `libwayland-dev` ve `libfontconfig1-dev`, çalıştırmak için bir
Vulkan sürücüsü (`mesa-vulkan-drivers`) gerekir. Paketi `packaging/package.sh` üretir.

## Çalıştırma

Önce değişkenlerin durduğu `~/.config/errand-api/default.env` (Windows'ta `%APPDATA%\errand-api\default.env`) dosyasını
oluşturabilirsiniz:

```
# Yorum satırı
base_url=http://127.0.0.1:8000
token=demo-token
```

Adres `http://` veya `https://` ile başlamalıdır. Tırnaksız bir değerde boşluktan sonra gelen `#` yorum başlatır;
böyle bir değer tırnak içinde yazılabilir: `parola="a #1"`. Satır başındaki `export` yok sayılır.

Ardından istek kaydedilip gönderilebilir. Örnekler macOS ve Linux kabuklarına göre yazıldı. `cmd.exe` tek tırnağı
tanımaz, Windows PowerShell 5 de tek tırnak içindeki çift tırnakları programa iletmez; orada gövde `--body-file` ile
dosyadan verilebilir.

```console
$ errand-api save create-user '{{base_url}}/users' \
    -H 'Content-Type: application/json' \
    -H 'Authorization: Bearer {{token}}' \
    -d '{"name": "Ada"}'
Saved create-user to /Users/ada/.config/errand-api/requests/create-user.toml

$ errand-api list
create-user  POST     {{base_url}}/users

$ errand-api send create-user
> POST {{base_url}}/users
> Content-Type: application/json
> Authorization: ***

< 201 Created (4 ms, 44 bytes)
< time: connect 0 ms, first byte 3 ms, download 0 ms
< content-type: application/json
< set-cookie: ***
< content-length: 44

{
  "id": 7,
  "name": "Ada",
  "tags": [
    "a",
    "b"
  ]
}

$ errand-api delete create-user
Deleted create-user
```

Kayıtlı istek değiştirilebilir, dosya yüklenebilir, curl'e ve curl'den çevrilebilir:

```console
$ errand-api edit create-user -H 'Accept: application/json' --remove-header Authorization
$ errand-api save upload '{{base_url}}/files' -F title=Rapor -F 'file=@rapor.pdf;type=application/pdf'
$ errand-api export create-user
$ errand-api import orders "curl -H 'Accept: application/json' https://api.example.com/orders"
```

`import` komutu metin verilmezse standart girdiden okur, böylece panodaki komut `pbpaste | errand-api import orders` ile
kaydedilebilir.

JSON gövdesi için `Content-Type` başlığı kendiliğinden eklenmez; örnekteki gibi `-H` ile verilmesi gerekir.

### Klasör çalıştırma, değer taşıma ve beklentiler

```console
$ errand-api save orders/sign-in '{{base_url}}/login' -d '{"password": "{{password|json}}"}' \
    --order 1 --capture 'token = json $.token' --expect 'status 200'
$ errand-api save orders/list '{{base_url}}/orders' --auth 'bearer {{token}}' \
    --order 2 --expect 'json $.total == 3' --expect 'time < 500'
$ errand-api run orders
ok    orders/sign-in  200 OK (4 ms, 85 bytes)
      ok   status 200
      = captured {{token}}
FAIL  orders/list     200 OK (5 ms, 313 bytes)
      FAIL json $.total == 3: got 4
      ok   time < 500

1 passed, 1 failed
error: 1 request(s) failed
```

`run` klasördeki istekleri `order` değerine, sonra adına göre gönderir. Biri başarısız olursa çıkış kodu 0 dışındadır.
Durum beklentisi yoksa 400 ve üstü durum da başarısızlık sayılır. `--stop-on-failure` ilk hatada durur.

| Kural | Örnekler |
| --- | --- |
| `--capture 'ad = kaynak'` | `id = json $.items[0].id`, `next = header Location`, `status`, `time`, `body` |
| `--expect 'kaynak koşul'` | `status 2xx`, `time < 500`, `header X-Id exists`, `json $.name == "Ada"`, `body contains ok` |
| Koşullar | `==`, `!=`, `<`, `<=`, `>`, `>=`, `contains`, `exists`, `missing` |
| `--auth` | `bearer {{token}}`, `basic ada:{{password}}`, `header X-Key: {{key}}`, `query key={{key}}` |

Girişteki gizli değer bir değişkenden gelmek zorundadır, açık yazılırsa kaydedilmez.

| Komut | İş |
| --- | --- |
| `list [klasör]`, `copy A B`, `rename A B` | Listeler, kopyalar, yeniden adlandırır (geçmişi de taşır) |
| `run [klasör veya istek]` | Sırayla gönderir ve denetler; adsız hepsini çalıştırır |
| `history ad`, `history ad --show 2`, `history --clear` | Saklanan yanıtları listeler, gösterir, siler |
| `diff A`, `diff A@3 A@1`, `diff A B` | Son iki yanıtı veya seçilen iki yanıtı karşılaştırır; 1 en yenisidir |
| `vars [hedef]`, `envs [hedef]` | Eksik değişkenleri ve hangi ortam dosyasında ne eksik olduğunu söyler; değerleri yazmaz |
| `export ad --as fetch` | `curl`, `fetch`, `python` veya `rust` kodu yazar |
| `import-file dosya.json [--into klasör]` | OpenAPI (JSON, YAML) veya Postman koleksiyonunu klasöre kaydeder |
| `forget ad` | `--session ad` ile saklanan değerleri ve çerezleri siler |

| Seçenek | Komut | Anlamı |
| --- | --- | --- |
| `-X`, `--method` | `save`, `edit` | GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS. `save` için varsayılan GET, gövde veya form varsa POST |
| `-H`, `--header` | `save`, `edit` | `Ad: değer` biçiminde başlık, birden çok kez verilebilir. `edit` aynı adlı başlığın yerine yazar |
| `-d`, `--body` | `save`, `edit` | Gövde metni. curl'den farklı olarak `@dosya` dosyayı okumaz, `--body-file` gerekir |
| `--body-file` | `save`, `edit` | Gövdeyi dosyadan, `-` ile standart girdiden okur |
| `-F`, `--form` | `save`, `edit` | `ad=metin` veya `ad=@dosya` form alanı, birden çok kez verilebilir. Gövdeyle birlikte kullanılmaz |
| `--graphql`, `--graphql-variables` | `save`, `edit` | GraphQL sorgusu ve değişkenleri; JSON gövdesi olarak gönderilir |
| `--auth`, `--capture`, `--expect`, `--order` | `save`, `edit` | Yukarıdaki kurallar; `edit` için `--no-auth`, `--no-capture`, `--no-expect` kaldırır |
| `--select` | `send` | Yanıttan yalnızca `$.items[0].id` gibi bir yoldaki değeri yazar |
| `--cookies` | `send`, `run`, `gui` | Sunucunun çerezlerini komut bitene kadar saklar ve geri gönderir |
| `--session` | `send`, `run`, `gui` | Alınan değerleri ve çerezleri adı verilen dosyada sonraki komutlara taşır |
| `--no-history` | `send`, `run`, `gui` | Yanıtı saklamaz. `ERRAND_API_NO_HISTORY=1` hep kapalı tutar |
| `--url`, `--rename`, `--remove-header`, `--no-body` | `edit` | Adresi veya adı değiştirir, başlığı veya gövdeyi kaldırır |
| `--force` | `save`, `import`, `import-file` | Aynı adlı kaydın üzerine yazar |
| `-e`, `--env` | `send`, `run`, `gui` | Ortam dosyası veya istek klasöründeki `staging.env` için yalnızca `staging`. Verilmezse `default.env` kullanılır |
| `-L`, `--follow` | `send`, `run`, `gui` | Yönlendirmeleri izler, en çok 10 kez |
| `--timeout` | `send`, `run`, `gui` | Saniye, 1 ile 3600 arası, varsayılan 30 |
| `--max-size` | `send`, `run`, `gui` | Yanıt gövdesi için bayt sınırı, en çok 1 GiB, varsayılan 10 MiB |
| `--dir` | hepsi | İstek klasörü. `ERRAND_API_DIR` ortam değişkeniyle de verilebilir |

### Pencere

`errand-api gui` aynı istek klasörünü pencerede açar. `errand-api.app` çift tıklanınca da aynı pencere açılır ve
`~/.config/errand-api` klasörünü kullanır (Windows'ta `errand-api.exe` ve `%APPDATA%\errand-api`). Solda kayıtlı istekler, sağda seçili istek, onun altında yanıtı durur.

- **Üstteki alana** `POST {{base_url}}/users {"name": "Ada"}` yazılıp Enter'a basılınca yeni bir istek açılır ve
  gönderilir. curl komutu yapıştırılabilir. Başka sözcükler kayıtlı isteklerde aranır.
- **İstek listesi** klasörlere ayrılır; her satırda yöntem, ad ve son yanıtın kodu ile süresi yazar. Klasör adına
  tıklanınca yalnızca o klasör görünür ve "Run folder" onu yukarıdan aşağı çalıştırır.
- **Variables** sekmesinde ortam dosyaları, her birinde kaç değişkenin eksik olduğu, değişkenler, çerez ve yönlendirme
  ayarları vardır. Gizli değerler `***` olarak görünür. Bir değişkene tıklanınca yalnızca bu oturum için değer
  verilebilir.
- **Yanıtta** durum kodu, süre, boyut, gövde, başlıklar ve saklanan yanıtlar vardır. Süre çubuğunun üzerine gelince
  bağlantı, ilk bayt ve indirme süreleri görünür.
- **Tree** JSON'u açılıp kapanan satırlarla gösterir; sözcükle veya `$.items[0]` gibi bir yolla aranır. Satırın
  üzerindeki düğmeler değeri sonraki istekler için değişken yapar, beklenti olarak ekler veya yolunu kopyalar.
- **History** saklanan yanıtları listeler ve seçilenle en yenisi arasındaki farkı gösterir.
- Bağlantı kurulamazsa, süre dolarsa veya sertifika kabul edilmezse yanıtın yerinde hata ve nedeni yazar.
- Dar pencerede liste gizlenir, sol üstteki düğmeyle açılır.
- İstekler kaydedilmeden arasında gezilebilir; pencere kapanırken kaydedilmemiş istek varsa sorulur.
- Tema sistemin açık/koyu ayarını izler, sağ üstteki menüden değiştirilebilir.

| Kısayol (Linux ve Windows'ta Cmd yerine Ctrl) | İş |
| --- | --- |
| Cmd+L, Esc | Üstteki alana geçer, ondan çıkar |
| Cmd+Enter, Cmd+Shift+Enter | İsteği gönderir, görünen isteklerin hepsini çalıştırır |
| Cmd+. | Gönderimi durdurur |
| Cmd+N, Cmd+D, Cmd+S, Cmd+Shift+Backspace | Boş istek açar, çoğaltır, kaydeder, siler |
| Alt+Yukarı, Alt+Aşağı | İstekler arasında geçer |
| Alt+Page Up, Alt+Page Down | Klasörler arasında geçer |
| Cmd+E, Cmd+B | Sonraki ortam dosyasına geçer, listeyi açıp kapatır |
| Cmd+Shift+F | Yanıtta arar |
| Cmd+W, Cmd+Q | Pencereyi kapatır ve programdan çıkar |

## Nasıl çalışır

Her istek `requests/<ad>.toml` dosyasında durur ve elle düzenlenebilir:

```toml
method = "POST"
url = "{{base_url}}/users"
headers = [
    "Content-Type: application/json",
    "Authorization: Bearer {{token}}",
]
body = '{"name": "Ada"}'

# Aşağıdakiler isteğe bağlıdır.
auth = "header X-Key: {{key}}"
capture = ["id = json $.id"]
expect = ["status 201", "time < 500"]
order = 2
```

Gövde yerine `form = ["ad=değer"]` veya `[graphql]` altında `query` ve `variables` yazılabilir. Önceki sürümün dosyaları
olduğu gibi çalışır.

- Değişkenler adreste, başlık değerlerinde, gövdede, form alanlarında, girişte ve beklentilerde geçerlidir. Yalnızca gönderirken doldurulur, dosyaya yazılmaz.
- İstek ekrana değişken adlarıyla yazılır, bu yüzden değişkenlerin değeri istek özetinde görünmez.
- Yanıt gövdesi standart çıktıya, geri kalan her şey standart hataya gider. `errand-api send x | jq .id` ve
  `errand-api send x > dosya` bu sayede çalışır.
- Maskeleme ada bakar: `authorization`, `cookie`, `token`, `secret`, `password`, `api-key` gibi parçalar içeren
  başlıklar ve adres parametreleri gizlenir. Gizli değerin nerede bittiği kesin bilinemediği için adresin ilk gizli
  parametreden sonraki bölümü de gösterilmez.
- Yönlendirme başka bir kaynağa (şema, ana makine veya port) geçerse adı gizli görünen veya değişken içeren başlıklar
  gönderilmez. 307 ve 308 gövdeyi yeniden ister; gövde başka kaynağa taşınmaz, o yanıt olduğu gibi gösterilir.
- `Accept-Encoding: gzip, deflate, br, zstd` kendiliğinden eklenir. `--max-size` hem gelen hem de açılmış boyuta uygulanır.
- Alınan değer ortam dosyasındaki aynı adlı değerin önüne geçer. `run` ve pencere onları bellekte tutar; `--session`
  verilirse `sessions/<ad>.json` dosyasına yazılır. Bu dosyadaki değerler ve çerezler maskelenmez, yalnızca sahibi okuyabilir.
- Geçmiş `history/<ad>.json` dosyasındadır: istek başına en çok 20 yanıt, gövdenin ilk 128 KB'ı. Gizli başlıklar ve adı
  gizli görünen JSON alanları yazılmadan önce `***` yapılır. Programın bildiği gizli değerler (adı gizli görünen veya
  girişte kullanılan değişkenler; ortam dosyasından, oturumdan veya o yanıttan) başlıkların ve gövdenin neresinde geçerse
  geçsin gizlenir: düz, JSON, URL ve HTML kaçışlı, Base64 içinde. Değişkenler sonradan eklendiyse eski kayıtlar olduğu
  gibi kalır; `errand-api history --clear` hepsini siler.
- Çerez yalnızca onu veren ana makineye, `Path`, `Secure` ve süre kurallarına uyarak geri gider.
- Form dosyası kaydedilmez, tam yolu kaydedilir ve gönderirken okunur. Bir istekte en çok 100 MiB form gönderilebilir.
- `export` adı gizli görünen başlık ve form alanlarında açık yazılmış değeri yazmaz, yerine bir değişken adı koyar ve bunu
  bildirir. Kod üretilirken değişkenler ortam değişkeni
  olarak okunur. `import` tanımadığı curl seçeneğinde durur, etkisi olmayanları bildirir. `"$TOKEN"` gibi kabuk değişkenleri
  `{{TOKEN}}` olur.
- Pencerede gönderme, açma ve biçimleme arka planda yapılır. İptal, bağlantıyı kapatır.
- `--timeout` ad çözümlemeden gövdenin son baytına kadar bütün süreyi kapsar.
- Kayıt önce geçici dosyaya yazılır, sonra adı değiştirilir. Yarıda kesilen kayıt eski dosyayı bozmaz. Dosyaları
  yalnızca sahibi okuyabilir.
- Sunucudan bir yanıt geldiyse 404 veya 500 olsa da çıkış kodu 0'dır. Bağlantı, zaman aşımı, boyut ve girdi
  hatalarında ve karşılanmayan beklentide 0 dışında bir kod döner.

| Dosya | Görevi |
| --- | --- |
| `cli.rs`, `commands.rs`, `commands/` | Argümanlar ve komutlar |
| `app_bundle.rs` | macOS'ta çift tıklamayla açılış |
| `workspace.rs`, `store.rs` | İstek klasörü ve dosyalar |
| `request.rs`, `address.rs`, `form.rs` | İsteğin, adresin ve formun doğrulanması |
| `auth.rs`, `graphql.rs` | Giriş ve GraphQL gövdesi |
| `rule.rs`, `rule/`, `json_path.rs` | Yanıttan değer alma ve beklentiler |
| `runner.rs`, `session.rs`, `cookies.rs` | Gönderip kuralları uygulama, istekler arasında taşınanlar |
| `history.rs`, `compare.rs`, `calendar.rs` | Saklanan yanıtlar, karşılaştırma, tarihler |
| `code.rs`, `code/` | Kod üretme |
| `collection.rs`, `collection/`, `importer.rs` | OpenAPI ve Postman dosyaları |
| `private_file.rs`, `limited_read.rs` | Güvenli yazma ve sınırlı okuma |
| `env_file.rs`, `template.rs` | Ortam dosyası ve `{{değişken}}` doldurma |
| `transport.rs`, `transport/` | Gönderme, yönlendirme, sıkıştırma, süre ve boyut sınırı |
| `curl.rs`, `curl/`, `shell_words.rs` | curl komutuna ve curl komutundan çevirme |
| `display.rs`, `mask.rs`, `secrets.rs` | Çıktı, ada göre gizleme ve bilinen gizli değerleri bulma |
| `gui.rs`, `gui/` | Pencere. `notebook.rs`, `command_line.rs`, `capsule.rs`, `json_tree.rs`, `draft.rs`, `environment.rs` ve `exchange.rs` pencereden bağımsızdır, `workbench/` düğmelerin işini yapar, `view/` yalnızca çizer |

Testler gerçek programı `127.0.0.1` üzerinde, sistemin seçtiği portu dinleyen sahte bir sunucuyla çalıştırır.
Penceredeki simgeler [Lucide](https://lucide.dev) kümesindendir (ISC lisansı) ve programa gömülüdür.
Pencerenin durum mantığı `cargo test --features gui` ile penceresiz denenir.

## Sınırlar

- **Windows:** Testler GitHub'ın Windows Server 2022 makinesinde koşar. Pencere orada ekran kartı olmadan açılıp ekran
  görüntüsüne bakıldı, kimse elle kullanmadı. HTTPS, Windows'un sertifika deposu, dosya seçme penceresi ve pano
  denenmedi.
- Windows'ta istek, ortam, oturum ve geçmiş dosyaları bulundukları klasörün izinlerini alır. Kullanıcı profili başkalarına
  kapalıdır, ama `--dir` veya `ERRAND_API_DIR` ile seçilen başka bir klasör açık olabilir.
- Windows'ta `con` ve `nul` gibi aygıt adları ve noktayla biten adlar istek adı olamaz.
- Windows'ta iptal edilen istek pencerede hemen durur ve sunucu bağlantının kapandığını görür. Sunucu kendi tarafını
  kapatmazsa arka plandaki bekleme `--timeout` süresine kadar sürebilir.
- `export` ile yazılan curl komutu macOS ve Linux kabukları içindir, `cmd.exe` ve PowerShell onu olduğu gibi çalıştırmaz.
- **macOS'ta denenenler** (macOS 27.3, Apple M4): Komut satırı, `127.0.0.1` üzerindeki sahte sunucularla denendi: bütün
  yöntemler, form, yönlendirme, sıkıştırma, büyük ve yavaş yanıt, kopan bağlantı, oturum, geçmiş ve Ctrl+C. Kendinden
  imzalı sertifika reddedildi. Pencere açık ve koyu temada, dar ve geniş boyutta, menüler ve Cmd kısayollarıyla denendi.
- **macOS'ta denenmeyenler:** Anahtar Zinciri'nde güvenilen yerel bir sertifika, pencerede panoya kopyalama ve panodan
  curl alma, dosya seçme penceresinde dosya seçmek (pencere açılıyor ve kapatılabiliyor) ve fare tıklaması; düğmeler
  klavyeyle ve erişilebilirlik üzerinden denendi. Eski macOS sürümlerinde deneme yapılmadı. Intel sürümü
  gerçek bir Intel Mac'te değil, Rosetta ile denenir.
- Pencere Linux'ta sanal ekranda (Xvfb) önceki görünümüyle elle denendi, yeni görünümüyle henüz denenmedi. Wayland
  oturumunda hiç denenmedi. Görünümün otomatik testi yoktur.
- Pencere yanıtın en çok ilk 1 MiB'lık bölümünü gösterir ve çok uzun satırları böler; Copy gövdenin tamamını alır.
- Ağaç en çok 50.000 satır gösterir; arama yalnızca bu satırlardadır.
- Pencerede adrese, üstteki alana veya gövdeye açık yazılmış gizli değer görünür. Yanıt gövdesi de maskelenmez.
- Pencere açıkken komut satırından yapılan kayıtlar, sağ üstteki menüdeki "Read the folder again" ile görünür.
- Ortam dosyaları pencerede düzenlenmez, metin düzenleyiciyle yazılır. Pencerede verilen değer oturumla biter.
- Dosyadan içe aktarmanın penceredeki seçme adımı sonuna kadar denenmedi; aynı işi yapan `import-file` komutu denendi.
- İptal, ad çözümlemeyi ve bağlantı kurmayı yarıda kesmez; pencere hemen boşa çıkar, bağlantı denemesi arka planda
  `--timeout` dolana kadar sürebilir.
- HTTPS otomatik testlerde yoktur. Linux'ta yerel bir `openssl` sunucusuyla elle denendi: güvenilmeyen sertifika
  reddedildi, güvenilen kabul edildi. macOS'ta yalnızca reddetme denendi.
- Doğrudan `-H` veya `-d` ile yazılan gizli değerler kabuk geçmişine ve istek dosyasına açık olarak girer. Bunun
  yerine değişken kullanılabilir. `default.env` şifrelenmez; `chmod 600` ile korunabilir.
- Yanıt gövdesi maskelenmez. Adı sıradan görünen bir başlığın veya parametrenin içindeki gizli değer ve iki kez
  yüzdeyle kodlanmış parametre adları da tanınmaz.
- Gövdenin içinde açık yazılmış gizli değerler `export` çıktısında da açık kalır.
- Adresin yolundaki ve sorgusundaki ASCII dışı karakterler yüzdeyle kodlanır, var olan `%20` gibi kodlar korunur.
  Boşluk kodlanmaz, `%20` yazılması gerekir. ASCII dışı ana makine adı kabul edilmez, `xn--` biçimi kullanılabilir.
- Değişken değeri, `|url` veya `|json` yazılmadıkça olduğu gibi konur. İç içe değişken çözülmez ve düz `{{` yazmanın yolu
  yoktur.
- `-d` gövdesi yalnızca UTF-8 metindir; ikili dosya formla yüklenebilir. HTTP/2 yoktur.
- JSON yolu tek bir değeri gösterir: `$.a[0]["b c"]`. Joker, dilim ve süzgeç yoktur. Çok değerli bir başlıkta kurallar
  ilkine bakar.
- Çerezin `Domain` özelliği dikkate alınmaz: alt alan adlarına çerez gitmez.
- Geçmişte bilinen gizli değerlerden 4 karakterden kısa olanlar aranmaz, yoksa ilgisiz metinler de gizlenirdi. Buna
  karşılık `password=test` gibi sıradan bir değer, geçtiği her yerde `***` olur. Programın bilmediği gizli değer (sunucunun
  sıradan adlı bir alanda verdiği yeni jeton, saklanan çerezin gövdeye yansıması) ve başka biçime çevrilmiş (özet, sıkıştırma)
  değer tanınmaz. Böyle istekler için `--no-history` kullanılabilir.
- Swagger 2 dosyaları ve Postman betikleri içe aktarılmaz. OpenAPI'de ağdaki `$ref` izlenmez. Aktarılamayanlar tek tek
  bildirilir.
- GraphQL için şema okuma ve tamamlama, istekler için koşul ve döngü, OAuth akışı, WebSocket yoktur.
- Yinelenen anahtarlı JSON gösterilirken yalnızca son değer kalır.
- `HTTPS_PROXY` gibi vekil sunucu değişkenleri ve `NO_PROXY` dikkate alınır, ancak vekil sunucuyla deneme yapılmadı.

## Lisans

[Apache-2.0](LICENSE). Programın içindeki açık kaynak kütüphanelerin ve simgelerin lisansları
[THIRD_PARTY_LICENSES.txt](THIRD_PARTY_LICENSES.txt) dosyasındadır. Güvenlik sorunları için [SECURITY.md](SECURITY.md)
okunabilir.
