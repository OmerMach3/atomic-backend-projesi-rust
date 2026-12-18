# Drag Race Backend

WebSocket tabanlı yarış sunucusu. Uygulama `0.0.0.0:8080` adresinde çalışır.

## Katmanlar

- `domain/`: Yarış mesajları ve alan modelleri.
- `application/`: Yarış akışını yöneten servis ve repository/yayın portları.
- `infrastructure/`: Bellek içi repository ve broadcast mesajlaşma uygulamaları.
- `presentation/`: Axum WebSocket endpoint'i ve gelen komutların yönlendirilmesi.

## Çalıştırma

```bash
cargo run
```

WebSocket endpoint'i: `/ws/race/{room_code}`.

## Oda ve yarış kuralları

- Bağlantı önce `{"action":"join","playerName":"Ali"}` ile odaya katılır.
  Aynı odadaki bağlı oyuncuların adları benzersiz olmalıdır. Bağlantı
  kopunca oyuncu odadan çıkarılır.
- Odaya ilk katılan kişi oda sahibidir ve yalnızca o
  `{"action":"start-race"}` gönderebilir. Sahip ayrılırsa sıradaki bağlı
  oyuncu sahip olur. Oda sahibi `ROOM_HOST` mesajındaki `playerName` ile
  bildirilir.
- `{"action":"brake"}` yalnızca odaya katılmış bağlantılardan kabul edilir.
  Aynı anda odada yalnızca bir yarış bulunabilir.
- Yarışa katılanlar başlangıç anındaki oyunculardır. Sonradan katılanlar
  mevcut yarışa sonuç gönderemez. Her yarışmacı kendi bağlantısı üzerinden
  yalnızca bir kez sonuç gönderebilir:
  `{"action":"reaction","playerName":"Ali","reactionTime":5,"distanceMeters":1.0}`.
  Üç alan da gereklidir.
- Başlangıçtan 15 saniye sonra veya fren komutunda bitiş denenir. Bütün
  yarışmacıların sonuçları gelirse iki saniye sonra bitiş denenir. Bitiş
  istendiğinde hiç sonuç yoksa yarış sonuç gelene kadar bekler. Oda tamamen
  boşalırsa devam eden yarış iptal edilir.
- Reddedilen komutun bağlantısına `{"type":"ERROR","message":"..."}` gönderilir.

Bu kurallar bağlantıya bağlı yetkilendirme sağlar; kullanıcı hesabı veya
yeniden bağlanan kişiyi doğrulayan kimlik doğrulama sağlamaz. Bir isim
boşaldığında başka bir bağlantı bu ismi alabilir.
