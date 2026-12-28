<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · **Türkçe** · [العربية](README.ar.md) · [Azərbaycanca](README.az.md) · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [हिन्दी](README.hi.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [中文](README.zh.md)

Claude Code için kalıcı hafıza. Antimatter her sohbeti kendi bilgisayarındaki tek bir arşivde tutar ve Claude'a orada arama yapacağı araçları verir: eski sohbetler, sıkıştırmanın şu anki sohbetten attıkları, kararlar, çözülmüş hatalar ve kurulu skill, ajan ve MCP sunucuların.

## Ne yapar

- **Arşiv.** Her Claude Code sohbeti kendiliğinden kaydedilir. Sıkıştırmadan sonra bile Claude sözleri aynen bulur.
- **Beyinler.** Her sohbetin amacını, kararlarını ve durumunu anlatan kısa bir özeti vardır. Genel beyin her yerde geçerli olanı tutar. Eski sürümler geri alınabilir.
- **Arama.** Yazım hatasını hoş görür, tam ifadeyi ve istenmeyen kelimeyi bilir, bu projede bulamazsa öbür projelerine bakar.
- **Dersler ve kararlar.** Çözülmüş hatalar ve gerekçesiyle kararlar, gerektiğinde geri gelir.
- **Zaman çizelgesi ve harcama.** Hangi gün ne olduğu ve her projenin kaç token harcadığı.
- **Gizli bilgi kalkanı.** Anahtar, token ve şifreler biçimlerinden tanınır ve kaydedilmeden önce gizlenir.
- **Sıkıştırma ve silme.** Uzun araç çıktıları kısaltılabilir. Sildiklerin çöp kutusuna gider; her şey silinmeden önce yedek alınır.
- **Gemini.** Claude, Gemini'ye soru sorabilir, dosya gönderebilir ve onun hazırladığı dosyaları getirebilir. Kendi Google hesabınla girersin ya da kendi API anahtarını kullanırsın.
- **Skill bulma.** `/antimatter-find-skilld`, skillsdirectory.com'da uygun skill'i arar, kullanır ve sonra kapatır.
- **Masaüstü uygulaması.** Claude'un hatırladıklarını 18 dilde oku, ara, düzelt ve sil. Claude da aynı işlevleri 24 araçla kendisi kullanabilir.

## Ne yapmaz

Modelin bağlam penceresi büyümez. Antimatter metni pencerenin dışında saklar, Claude da gereken parçayı geri getirir. "2 milyar token", modelin bir anda gördüğü değil, arşivin tasarlandığı büyüklüktür.

## Sürüm 2'deki yenilikler

- **Çok daha az token.** Gerçek bir arşivdeki denememizde oturum başında eklenen metin 3.008 karakterden 701'e, sıkıştırmadan sonra eklenen 7.068'den 2.097'ye, 25 soruda eklenen toplam 31.762'den 12.198'e indi. Harcama azaldı, sıfır olmadı.
- **Daha sessiz hatırlama.** Eski kayıtlar yalnız mesaja iyi uyduğunda gösterilir; `CLAUDE.md` dosyan aynı şeyi zaten söylüyorsa gösterilmez.
- **Hepsini bağla.** Tek düğme, bulunan bütün uygulamaları bağlar.
- **Güncelle.** Tek düğme denetler, indirir ve kurar.
- **Harita.** Bir proje klasöründeki dosyaları ve aralarındaki bağlantıları gösterir; Claude da ona sorabilir.
- **MCP sunucuları.** Herkese açık kayıtta ara, ne çalıştıracağını gör, sonra uygulamalarına ekle ya da kaldır.

## Kurulum

1. [Releases](https://github.com/terare42/Antimatter-MCP/releases) sayfasından `Antimatter_2.1.1_x64-setup.exe` dosyasını indir ve çalıştır.
2. Yeni bir Claude Code oturumu başlat.

Hepsi bu: kurulum, bulduğu desteklenen her uygulamayı bağlar. Kurulum dosyası ücretli bir sertifikayla imzalı değil, bu yüzden Windows uyarı gösterebilir.

2.1.1 sürümü Windows 11'de derlendi ve denendi. Kod macOS ve Linux için de yazıldı ama oralarda henüz çalıştırılmadı.

## Bilgisayarında ne değişir

| Nerede | Ne |
|---|---|
| `~/.antimatter/` | arşiv, yedekler ve program |
| `~/.claude.json` | bir MCP sunucusu, `Antimatter` |
| `~/.claude/settings.json` | dört kanca: oturum başı, her mesaj, başarısız araç, sıkıştırma |
| `~/.claude/skills/` | iki skill: `antimatter` ve `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | Claude'a bu hafızayı kullanmasını söyleyen, işaretli bir bölüm |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | uygulama kuruluysa birer MCP sunucusu |

Bu dosyalardaki diğer her şey olduğu gibi kalır. Yalnız Claude Code sohbetleri kendiliğinden arşivlenir; öbür uygulamalar arayabilir, okuyabilir ve not ekleyebilir.

## Gemini

- **Google ile:** Giriş, senin kurduğun Google programı [Antigravity CLI](https://antigravity.google/docs/cli) üzerinden yapılır. Antimatter şifreni ve giriş tokenlarını hiç görmez.
- **API anahtarıyla:** [Google AI Studio](https://aistudio.google.com/apikey)'da bir anahtar oluştur ve uygulamaya gir. Anahtar, sisteminin anahtar kasasında saklanır.

Google, kişisel hesaplardan ve ücretsiz API katmanından gönderilenleri ürünlerini geliştirmek için kullanabilir, bunları insanlar da okuyabilir. Gizli dosyaları bu yolla gönderme.

Açık projenin dışındaki dosyalar ancak ikinci, onaylı bir çağrıyla Gemini'ye gider; böylece Claude önce sana sorabilir. Gemini konuşmaları ayrı yerde, `~/.antimatter/gemini/` içinde durur; sır kalkanı ve "her şeyi sil" onları kapsamaz.

## Gizlilik

- Arşiv bilgisayarında kalır. Antimatter interneti yalnız güncelleme, skill ve MCP sunucusu bulma ve Gemini için, yalnız sen ya da Claude istediğinde kullanır.
- Claude'un arayıp bulduğu metin sohbetin parçası olur ve diğer metinler gibi modele gider.
- Gizli bilgi kalkanı yaygın türleri yakalar, hepsini değil.
- Arşiv şifreli değildir. Dosyalarını okuyabilen herkes onu da okuyabilir.
- Silme, daha önce aldığın yedekleri ve Claude Code'un kendi dosyalarını değiştirmez. Diskte yer, çöp kutusu boşaltılınca açılır.

## Komutlar

| Komut | |
|---|---|
| `antimatter install` | Claude Code'a bağlar |
| `antimatter uninstall` | bağlantıyı kaldırır; arşiv kalır |
| `antimatter apps` | desteklenen uygulamalar ve hangilerinin bağlı olduğu |
| `antimatter connect all` | bulunan her uygulamayı bağlar |
| `antimatter disconnect all` | bütün bağlantıları kaldırır |
| `antimatter status` | arşivin büyüklüğü ve durumu |

Program `~/.antimatter/bin/antimatter` yolundadır. Claude için kendi kurallarını `~/.antimatter/rules.md` dosyasına yaz; hazır kurallardan önce gelirler.

## Kaldırma

Antimatter'ı Windows ayarlarından kaldır. Bağlantılar çıkarılır, arşiv kalır. Arşivi de silmek için `~/.antimatter/` klasörünü sil.

## Kendin derle

[Rust](https://rustup.rs) 1.89 ya da yenisi, Python 3 ve [Tauri 2'nin gereksinimleri](https://v2.tauri.app/start/prerequisites/) gerekir. Kurulum dosyası için ayrıca `cargo install tauri-cli`.

```
python release.py --bundle
cargo test --workspace
```

Sonuç `dist/` klasöründedir. Geliştiriciler için daha fazlası (İngilizce): [DEVELOPING.md](../DEVELOPING.md).

## Lisans

Apache-2.0. [LICENSE](../LICENSE) dosyasına bak.
