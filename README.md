# errand-api

HTTP isteklerini adıyla kaydeden, düzenleyen ve gönderen küçük bir araç (küçük Postman). Komut satırından veya isteğe bağlı
pencereden kullanılabilir.

![Açık temada solda kayıtlı istekler, sağda istek ve renklendirilmiş JSON yanıtı](docs/ekran.png)

![Aynı pencere koyu temada](docs/ekran-koyu.png)

## Ne yapar

- Yöntem, adres, başlık ve gövdeyi okunabilir bir TOML dosyasına kaydeder.
- `{{base_url}}` gibi değişkenleri bir ortam dosyasından doldurur. Tanımsız değişken, adını söyleyen bir hatadır.
- Durum kodunu, süreyi, başlıkları ve girintili JSON'u gösterir.
- `Authorization`, `Cookie` gibi gizli başlıkları `***` olarak yazar.
- Zaman aşımı ve en büyük yanıt boyutu ayarlanabilir.
- İstenirse yönlendirmeleri izler, gzip ve deflate yanıtları açar, dosya yükler (multipart).
- İsteği curl komutu olarak yazar, curl komutunu istek olarak kaydeder.

## Çalıştırma

Güncel kararlı Rust (1.101 ile denendi; pencere için daha eskisi yetmeyebilir) ve bir C derleyicisi gerekir (macOS'ta Xcode komut satırı araçları). Kurulum için depo klasöründe
`cargo install --locked --path .` komutunu, pencereyi de istiyorsanız
`cargo install --locked --features gui --path .` komutunu kullanabilirsiniz. Linux'ta pencere için ayrıca
`libxkbcommon-x11-dev`, `libwayland-dev`, `libfontconfig1-dev` ve bir Vulkan sürücüsü (`mesa-vulkan-drivers`) gerekir.

Önce değişkenlerin durduğu `~/.config/errand-api/default.env` dosyasını oluşturabilirsiniz:

```
# Yorum satırı
base_url=http://127.0.0.1:8000
token=demo-token
```

Adres `http://` veya `https://` ile başlamalıdır. Tırnaksız bir değerde boşluktan sonra gelen `#` yorum başlatır;
böyle bir değer tırnak içinde yazılabilir: `parola="a #1"`. Satır başındaki `export` yok sayılır.

Ardından istek kaydedilip gönderilebilir:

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

| Seçenek | Komut | Anlamı |
| --- | --- | --- |
| `-X`, `--method` | `save`, `edit` | GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS. `save` için varsayılan GET, gövde veya form varsa POST |
| `-H`, `--header` | `save`, `edit` | `Ad: değer` biçiminde başlık, birden çok kez verilebilir. `edit` aynı adlı başlığın yerine yazar |
| `-d`, `--body` | `save`, `edit` | Gövde metni. curl'den farklı olarak `@dosya` dosyayı okumaz, `--body-file` gerekir |
| `--body-file` | `save`, `edit` | Gövdeyi dosyadan, `-` ile standart girdiden okur |
| `-F`, `--form` | `save`, `edit` | `ad=metin` veya `ad=@dosya` form alanı, birden çok kez verilebilir. Gövdeyle birlikte kullanılmaz |
| `--url`, `--rename`, `--remove-header`, `--no-body` | `edit` | Adresi veya adı değiştirir, başlığı veya gövdeyi kaldırır |
| `--force` | `save`, `import` | Aynı adlı kaydın üzerine yazar |
| `-e`, `--env` | `send`, `gui` | Ortam dosyası. Verilmezse istek klasöründeki `default.env` kullanılır |
| `-L`, `--follow` | `send`, `gui` | Yönlendirmeleri izler, en çok 10 kez |
| `--timeout` | `send`, `gui` | Saniye, 1 ile 3600 arası, varsayılan 30 |
| `--max-size` | `send`, `gui` | Yanıt gövdesi için bayt sınırı, en çok 1 GiB, varsayılan 10 MiB |
| `--dir` | hepsi | İstek klasörü. `ERRAND_API_DIR` ortam değişkeniyle de verilebilir |

### Pencere

`errand-api gui` pencereyi açar. Aynı istek klasörünü kullanır, kaydetmeden de istek gönderilebilir.

| Kısayol (Linux'ta Cmd yerine Ctrl) | İş |
| --- | --- |
| Cmd+Enter, adres kutusunda Enter | Gönderir |
| Cmd+. | Gönderimi iptal eder |
| Cmd+S, Cmd+N, Cmd+L | Kaydeder, yeni istek açar, adres kutusuna geçer |
| Cmd+Shift+F | Yanıtta arar |
| Alt+Yukarı, Alt+Aşağı | Kayıtlı istekler arasında geçer |
| Sekme | Alanlar arasında geçer |
| Cmd+W, Cmd+Q | Pencereyi kapatır ve programdan çıkar |

- Ortam dosyası listesinde istek klasöründeki `.env` dosyaları görünür, klasör düğmesiyle başka dosya seçilebilir.
- "Params" sekmesi adresin parametrelerini satır satır gösterir. Satır değişince adres, adres değişince satırlar güncellenir.
- Üstteki arama kutusu istekleri adına, yöntemine ve adresine göre süzer.
- Dar pencerede istek listesi gizlenir, sol üstteki düğmeyle veya arama yapınca açılır.
- "Import curl" panodaki curl komutunu okur, "Copy as curl" isteği panoya kopyalar.
- Gizli başlık ve parametre değerleri nokta olarak görünür, göz düğmesiyle açılabilir. Yanıttaki gizli başlıklar hep `***` olur ve
  öyle kopyalanır.
- Tema sistemin açık/koyu ayarını izler, sağ üstteki düğmeyle değiştirilebilir.
- Kaydedilmemiş değişiklik varken başka isteğe geçilirse veya pencere kapatılırsa onay istenir.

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
```

- Değişkenler adreste, başlık değerlerinde, gövdede ve form alanlarında geçerlidir. Yalnızca gönderirken doldurulur, dosyaya yazılmaz.
- İstek ekrana değişken adlarıyla yazılır, bu yüzden değişkenlerin değeri istek özetinde görünmez.
- Yanıt gövdesi standart çıktıya, geri kalan her şey standart hataya gider. `errand-api send x | jq .id` ve
  `errand-api send x > dosya` bu sayede çalışır.
- Maskeleme ada bakar: `authorization`, `cookie`, `token`, `secret`, `password`, `api-key` gibi parçalar içeren
  başlıklar ve adres parametreleri gizlenir. Gizli değerin nerede bittiği kesin bilinemediği için adresin ilk gizli
  parametreden sonraki bölümü de gösterilmez.
- Yönlendirme başka bir kaynağa (şema, ana makine veya port) geçerse adı gizli görünen veya değişken içeren başlıklar
  gönderilmez. 307 ve 308 gövdeyi yeniden ister; gövde başka kaynağa taşınmaz, o yanıt olduğu gibi gösterilir.
- `Accept-Encoding: gzip, deflate` kendiliğinden eklenir. `--max-size` hem gelen hem de açılmış boyuta uygulanır.
- Form dosyası kaydedilmez, tam yolu kaydedilir ve gönderirken okunur. Bir istekte en çok 100 MiB form gönderilebilir.
- `export` adı gizli görünen başlık ve form alanlarında açık yazılmış değeri yazmaz, yerine bir değişken adı koyar ve bunu
  bildirir. `import` tanımadığı curl seçeneğinde durur, etkisi olmayanları bildirir. `"$TOKEN"` gibi kabuk değişkenleri
  `{{TOKEN}}` olur.
- Pencerede gönderme, açma ve biçimleme arka planda yapılır. İptal, bağlantıyı kapatır.
- `--timeout` ad çözümlemeden gövdenin son baytına kadar bütün süreyi kapsar.
- Kayıt önce geçici dosyaya yazılır, sonra adı değiştirilir. Yarıda kesilen kayıt eski dosyayı bozmaz. Dosyaları
  yalnızca sahibi okuyabilir.
- Sunucudan bir yanıt geldiyse 404 veya 500 olsa da çıkış kodu 0'dır. Bağlantı, zaman aşımı, boyut ve girdi
  hatalarında 0 dışında bir kod döner.

| Dosya | Görevi |
| --- | --- |
| `cli.rs`, `commands.rs` | Argümanlar ve komutlar |
| `workspace.rs`, `store.rs` | İstek klasörü ve dosyalar |
| `request.rs`, `address.rs`, `form.rs` | İsteğin, adresin ve formun doğrulanması |
| `private_file.rs`, `limited_read.rs` | Güvenli yazma ve sınırlı okuma |
| `env_file.rs`, `template.rs` | Ortam dosyası ve `{{değişken}}` doldurma |
| `transport.rs`, `transport/` | Gönderme, yönlendirme, sıkıştırma, süre ve boyut sınırı |
| `curl.rs`, `curl/`, `shell_words.rs` | curl komutuna ve curl komutundan çevirme |
| `display.rs`, `mask.rs` | Çıktı ve gizleme |
| `gui.rs`, `gui/` | Pencere. `draft.rs`, `exchange.rs`, `query.rs` ve `request_list.rs` pencereden bağımsız durumdur, `view/` yalnızca çizer |

Testler gerçek programı `127.0.0.1` üzerinde, sistemin seçtiği portu dinleyen sahte bir sunucuyla çalıştırır.
Penceredeki simgeler [Lucide](https://lucide.dev) kümesindendir (ISC lisansı) ve programa gömülüdür.
Pencerenin durum mantığı `cargo test --features gui` ile penceresiz denenir.

## Sınırlar

- **macOS'ta denenmedi.** Geliştirme ve testler Linux'ta yapıldı. Rust kodu `aarch64-apple-darwin` hedefi için
  yalnızca tür denetiminden geçti; Mac'te derlenip çalıştırılmadı. Sertifikalar Mac'te Anahtar Zinciri üzerinden
  denetlenir, bu yol da denenmedi.
- Pencere Linux'ta sanal ekranda (Xvfb) elle denendi. **Mac'te hiç açılmadı**; menü, Cmd kısayolları, sistem teması ve
  dosya seçme penceresi orada denenmedi. Wayland oturumunda da denenmedi. Dosya seçme penceresinin Linux'ta yalnızca
  bulunamadığı durumdaki hatası denendi. Görünümün otomatik testi yoktur.
- Pencere yanıtın en çok ilk 1 MiB'lık bölümünü gösterir ve çok uzun satırları böler; Copy gövdenin tamamını alır.
- Pencerenin adres kutusuna açık yazılmış gizli değer görünür. Gövde de maskelenmez. Ad gizli görünüyorsa form alanı maskelenir. Pencere açıkken komut satırından
  yapılan kayıtlar, pencerede bir istek kaydedilene veya yeniden açılana kadar listede görünmez.
- İptal, ad çözümlemeyi ve bağlantı kurmayı yarıda kesmez; pencere hemen boşa çıkar, bağlantı denemesi arka planda
  `--timeout` dolana kadar sürebilir.
- HTTPS otomatik testlerde yoktur. Linux'ta yerel bir `openssl` sunucusuyla elle denendi: güvenilmeyen sertifika
  reddedildi, güvenilen kabul edildi.
- Doğrudan `-H` veya `-d` ile yazılan gizli değerler kabuk geçmişine ve istek dosyasına açık olarak girer. Bunun
  yerine değişken kullanılabilir. `default.env` şifrelenmez; `chmod 600` ile korunabilir.
- Yanıt gövdesi maskelenmez. Adı sıradan görünen bir başlığın veya parametrenin içindeki gizli değer ve iki kez
  yüzdeyle kodlanmış parametre adları da tanınmaz.
- Gövdenin içinde açık yazılmış gizli değerler `export` çıktısında da açık kalır.
- Adresin yolundaki ve sorgusundaki ASCII dışı karakterler yüzdeyle kodlanır, var olan `%20` gibi kodlar korunur.
  Boşluk kodlanmaz, `%20` yazılması gerekir. ASCII dışı ana makine adı kabul edilmez, `xn--` biçimi kullanılabilir.
- Değişken değerlerindeki `&` veya `"` gibi özel karakterler adres ya da JSON için kaçışlanmaz. İç içe değişken çözülmez ve düz `{{` yazmanın yolu yoktur.
- `-d` gövdesi yalnızca UTF-8 metindir; ikili dosya formla yüklenebilir. HTTP/2, brotli ve zstd açma, çerez saklama yoktur.
- Yinelenen anahtarlı JSON gösterilirken yalnızca son değer kalır.
- `HTTPS_PROXY` gibi vekil sunucu değişkenleri ve `NO_PROXY` dikkate alınır, ancak vekil sunucuyla deneme yapılmadı.
