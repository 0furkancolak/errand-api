# errand-api

HTTP isteklerini adıyla kaydeden, listeleyen, gönderen ve silen küçük bir komut satırı aracı (küçük Postman).

## Ne yapar

- Yöntem, adres, başlık ve gövdeyi okunabilir bir TOML dosyasına kaydeder.
- `{{base_url}}` gibi değişkenleri bir ortam dosyasından doldurur. Tanımsız değişken, adını söyleyen bir hatadır.
- Durum kodunu, süreyi, başlıkları ve girintili JSON'u gösterir.
- `Authorization`, `Cookie` gibi gizli başlıkları `***` olarak yazar.
- Zaman aşımı ve en büyük yanıt boyutu ayarlanabilir.

## Çalıştırma

Güncel kararlı Rust (1.97 ile denendi) ve bir C derleyicisi gerekir (macOS'ta Xcode komut satırı araçları). Kurulum için depo klasöründe
`cargo install --locked --path .` komutunu kullanabilirsiniz.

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

JSON gövdesi için `Content-Type` başlığı kendiliğinden eklenmez; örnekteki gibi `-H` ile verilmesi gerekir.

| Seçenek | Komut | Anlamı |
| --- | --- | --- |
| `-X`, `--method` | `save` | GET, HEAD, POST, PUT, PATCH, DELETE, OPTIONS. Varsayılan GET, gövde varsa POST |
| `-H`, `--header` | `save` | `Ad: değer` biçiminde başlık, birden çok kez verilebilir |
| `-d`, `--body` | `save` | Gövde metni. curl'den farklı olarak `@dosya` dosyayı okumaz, `--body-file` gerekir |
| `--body-file` | `save` | Gövdeyi dosyadan, `-` ile standart girdiden okur |
| `--force` | `save` | Aynı adlı kaydın üzerine yazar |
| `-e`, `--env` | `send` | Ortam dosyası. Verilmezse istek klasöründeki `default.env` kullanılır |
| `--timeout` | `send` | Saniye, 1 ile 3600 arası, varsayılan 30 |
| `--max-size` | `send` | Yanıt gövdesi için bayt sınırı, en çok 1 GiB, varsayılan 10 MiB |
| `--dir` | hepsi | İstek klasörü. `ERRAND_API_DIR` ortam değişkeniyle de verilebilir |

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

- Değişkenler adreste, başlık değerlerinde ve gövdede geçerlidir. Yalnızca gönderirken doldurulur, dosyaya yazılmaz.
- İstek ekrana değişken adlarıyla yazılır, bu yüzden değişkenlerin değeri istek özetinde görünmez.
- Yanıt gövdesi standart çıktıya, geri kalan her şey standart hataya gider. `errand-api send x | jq .id` ve
  `errand-api send x > dosya` bu sayede çalışır.
- Maskeleme ada bakar: `authorization`, `cookie`, `token`, `secret`, `password`, `api-key` gibi parçalar içeren
  başlıklar ve adres parametreleri gizlenir. Gizli değerin nerede bittiği kesin bilinemediği için adresin ilk gizli
  parametreden sonraki bölümü de gösterilmez.
- `--timeout` ad çözümlemeden gövdenin son baytına kadar bütün süreyi kapsar.
- Kayıt önce geçici dosyaya yazılır, sonra adı değiştirilir. Yarıda kesilen kayıt eski dosyayı bozmaz. Dosyaları
  yalnızca sahibi okuyabilir.
- Sunucudan bir yanıt geldiyse 404 veya 500 olsa da çıkış kodu 0'dır. Bağlantı, zaman aşımı, boyut ve girdi
  hatalarında 0 dışında bir kod döner.

| Dosya | Görevi |
| --- | --- |
| `cli.rs`, `commands.rs` | Argümanlar ve dört komut |
| `request.rs`, `store.rs` | İsteğin doğrulanması ve dosyada saklanması |
| `private_file.rs`, `limited_read.rs` | Güvenli yazma ve sınırlı okuma |
| `env_file.rs`, `template.rs` | Ortam dosyası ve `{{değişken}}` doldurma |
| `transport.rs` | İsteğin gönderilmesi, süre ve boyut sınırı |
| `display.rs`, `mask.rs` | Çıktı ve gizleme |

Testler gerçek programı `127.0.0.1` üzerinde, sistemin seçtiği portu dinleyen sahte bir sunucuyla çalıştırır.

## Sınırlar

- **macOS'ta denenmedi.** Geliştirme ve testler Linux'ta yapıldı. Rust kodu `aarch64-apple-darwin` hedefi için
  yalnızca tür denetiminden geçti; Mac'te derlenip çalıştırılmadı. Sertifikalar Mac'te Anahtar Zinciri üzerinden
  denetlenir, bu yol da denenmedi.
- HTTPS otomatik testlerde yoktur. Linux'ta yerel bir `openssl` sunucusuyla elle denendi: güvenilmeyen sertifika
  reddedildi, güvenilen kabul edildi.
- Doğrudan `-H` veya `-d` ile yazılan gizli değerler kabuk geçmişine ve istek dosyasına açık olarak girer. Bunun
  yerine değişken kullanılabilir. `default.env` şifrelenmez; `chmod 600` ile korunabilir.
- Yanıt gövdesi maskelenmez. Adı sıradan görünen bir başlığın veya parametrenin içindeki gizli değer ve iki kez
  yüzdeyle kodlanmış parametre adları da tanınmaz.
- Yönlendirmeler izlenmez, 3xx yanıtı olduğu gibi gösterilir.
- Adresin yolundaki ve sorgusundaki ASCII dışı karakterler yüzdeyle kodlanır, var olan `%20` gibi kodlar korunur.
  Boşluk kodlanmaz, `%20` yazılması gerekir. ASCII dışı ana makine adı kabul edilmez, `xn--` biçimi kullanılabilir.
- Değişken değerlerindeki `&` veya `"` gibi özel karakterler adres ya da JSON için kaçışlanmaz. İç içe değişken çözülmez ve düz `{{` yazmanın yolu yoktur.
- Gövde yalnızca UTF-8 metindir. Dosya yükleme (multipart), HTTP/2, sıkıştırılmış yanıt açma ve çerez saklama yoktur.
- Yinelenen anahtarlı JSON gösterilirken yalnızca son değer kalır.
- `HTTPS_PROXY` gibi vekil sunucu değişkenleri ve `NO_PROXY` dikkate alınır, ancak vekil sunucuyla deneme yapılmadı.
