<img src="../crates/app/icons/icon.png" width="96" alt="">

# Antimatter MCP

<!-- languages -->

[English](../README.md) · [Türkçe](README.tr.md) · [العربية](README.ar.md) · **Azərbaycanca** · [Deutsch](README.de.md) · [Español](README.es.md) · [Français](README.fr.md) · [हिन्दी](README.hi.md) · [Bahasa Indonesia](README.id.md) · [Italiano](README.it.md) · [日本語](README.ja.md) · [한국어](README.ko.md) · [Nederlands](README.nl.md) · [Polski](README.pl.md) · [Português](README.pt.md) · [Русский](README.ru.md) · [Українська](README.uk.md) · [中文](README.zh.md)

Claude Code üçün daimi yaddaş. Antimatter hər söhbəti öz kompüterindəki vahid arxivdə saxlayır və Claude-a orada axtarış etmək üçün alətlər verir: əvvəlki söhbətlər, sıxılmanın cari söhbətdən çıxardıqları, qərarlar, həll edilmiş xətalar və quraşdırdığın skill-lər, agentlər və MCP serverləri.

![Antimatter: the Decisions page (demo data)](app.png)

## Nə edir

- **Arxiv.** Hər Claude Code söhbəti özü yadda saxlanılır. Sıxılmadan sonra da Claude sözləri eynilə tapır.
- **Beyinlər.** Hər söhbətin məqsədi, qərarları və vəziyyəti barədə qısa xülasəsi var. Ümumi beyin hər yerdə keçərli olanı saxlayır. Köhnə versiyaları geri qaytarmaq olar.
- **Axtarış.** Yazı səhvlərini bağışlayır, dəqiq ifadələri və istənməyən sözləri nəzərə alır, bu layihədə heç nə olmayanda digər layihələrinə baxır.
- **Dərslər və qərarlar.** Həll edilmiş xətalar və səbəbləri ilə birlikdə qərarlar lazım olanda yenidən üzə çıxır.
- **Zaman xətti və sərfiyyat.** Hansı gün nə baş verib və hər layihə neçə token sərf edib.
- **Məxfi məlumat qalxanı.** Açarlar, tokenlər və parollar formasından tanınır və saxlanmazdan əvvəl gizlədilir.
- **Sıxma və silmə.** Uzun alət çıxışlarını qısaltmaq olar. Sildiklərin zibil qutusuna gedir, hər şey silinməzdən əvvəl isə ehtiyat nüsxə yaradılır.
- **Gemini.** Claude Gemini-yə sual verə, ona fayl göndərə və onun hazırladığı faylları gətirə bilər. Öz Google hesabınla daxil olursan və ya öz API açarından istifadə edirsən.
- **Skill tapmaq.** `/antimatter-find-skilld` skillsdirectory.com saytında uyğun skill axtarır, ondan istifadə edir və yenidən söndürür.
- **Masaüstü tətbiqi.** Claude-un xatırladıqlarını 18 dildə oxu, axtar, düzəlt və sil. Claude eyni funksiyalardan 35 alət vasitəsilə özü də istifadə edə bilər.

## Nə etmir

Modelin kontekst pəncərəsi böyümür. Antimatter mətni pəncərədən kənarda saxlayır, Claude isə lazım olan hissələri geri gətirir. "3 milyard token" arxivin nəzərdə tutulduğu ölçüdür, modelin bir dəfəyə gördüyü deyil.

## 2.2 versiyasında yeniliklər

- **Xəta əyləci.** Claude əvvəllər xəta vermiş əmri yenidən işə salmazdan əvvəl xəbərdarlıq alır və həlli varsa, onu da görür.
- **Baxım.** Eyni düzəlişi təkrar-təkrar edəndə qayda təklif edir, yarımçıq qalan işləri toplayır, silinmiş fayllardan bəhs edən və ya bir-birinə zidd olan qeydləri göstərir. Sən təsdiq etməyincə heç nə dəyişmir.
- **Şəxsi qovluqlar və söhbətlər.** Seçdiklərin bundan sonra arxivlənmir.
- **Quraşdırmazdan əvvəl yoxlama.** Skill-lər və MCP serverləri şübhəli məzmuna görə yoxlanılır, quraşdırılmış olan dəyişəndə sənə xəbər verilir. Yoxlama hər təhlükəni tuta bilməz.
- **İçəri köçürmə.** ChatGPT, claude.ai və Gemini-dən endirdiyin söhbətləri gətirir.
- **Söhbətdən skill və həftənin xülasəsi** — xülasə paylaşa biləcəyin tək bir səhifədir.

## 2-ci versiyada yeniliklər

- **Xeyli az token.** Bir real arxivdə apardığımız sınaqda sessiyanın əvvəlində əlavə olunan mətn 3008 simvoldan 701-ə, sıxılmadan sonra 7068-dən 2097-yə, 25 sualda isə cəmi 31762-dən 12198-ə düşdü. Sərfiyyat azaldı, sıfır olmadı.
- **Daha səssiz xatırlama.** Köhnə qeydlər yalnız mesaja yaxşı uyğun gələndə göstərilir; `CLAUDE.md` faylın eyni şeyi deyirsə, göstərilmir.
- **Hamısını qoş.** Bir düymə tapılan bütün tətbiqləri qoşur.
- **Yenilə.** Bir düymə yoxlayır, endirir və quraşdırır.
- **Xəritə.** Layihə qovluğundakı faylları və aralarındakı bağları göstərir; Claude da ondan soruşa bilər.
- **MCP serverləri.** Açıq reyestrdə axtar, nəyin işə düşəcəyini gör, sonra tətbiqlərinə əlavə et və ya sil.

## Quraşdırma

1. [Releases](https://github.com/terare42/Antimatter-MCP/releases) səhifəsindən `Antimatter_2.2.0_x64-setup.exe` faylını endir və işə sal.
2. Yeni Claude Code sessiyası başlat.

Vəssalam: quraşdırıcı tapdığı hər dəstəklənən tətbiqi qoşur. Quraşdırıcı pullu sertifikatla imzalanmayıb, ona görə Windows xəbərdarlıq göstərə bilər.

2.2.0 versiyası Windows 11 üçün hazırlanıb. Testlər Linux və macOS-da da keçir, amma tətbiq orada hələ istifadə olunmayıb. Hər ikisində proqramı özün yığmalısan.

## Kompüterində nə dəyişir

| Harada | Nə |
|---|---|
| `~/.antimatter/` | arxiv, ehtiyat nüsxələr və proqram |
| `~/.claude.json` | bir MCP serveri, `Antimatter` |
| `~/.claude/settings.json` | beş hook: sessiyanın başlanğıcı, hər mesaj, hər əmrdən əvvəl, uğursuz alətlər, sıxılma |
| `~/.claude/skills/` | iki skill: `antimatter` və `antimatter-find-skilld` |
| `~/.claude/CLAUDE.md` | Claude-a bu yaddaşdan istifadə etməyi deyən işarələnmiş bir blok |
| Claude Desktop, Codex, Gemini CLI, Antigravity, OpenCode | tətbiq quraşdırılıbsa, hər birində bir MCP serveri |

Həmin fayllarda qalan hər şey olduğu kimi qalır. Yalnız Claude Code söhbətləri özü arxivlənir; digər tətbiqlər axtara, oxuya və qeyd əlavə edə bilər.

## Gemini

- **Google ilə:** giriş Google-un öz proqramı [Antigravity CLI](https://antigravity.google/docs/cli) vasitəsilə olur, onu özün quraşdırırsan. Antimatter parolunu və giriş tokenlərini heç vaxt görmür.
- **API açarı ilə:** [Google AI Studio](https://aistudio.google.com/apikey)-da bir açar yarat və tətbiqə daxil et. O, sisteminin parol anbarında saxlanılır.

Google şəxsi hesablar və pulsuz API səviyyəsi vasitəsilə göndərilənlərdən məhsullarını yaxşılaşdırmaq üçün istifadə edə bilər və insanlar onu oxuya bilər. Məxfi faylları bu yolla göndərmə.

Açıq layihədən kənardakı fayllar Gemini-yə yalnız ikinci, təsdiqlənmiş çağırışdan sonra göndərilir ki, Claude əvvəlcə səndən soruşa bilsin. Gemini ilə söhbətlər ayrıca, `~/.antimatter/gemini/` qovluğunda saxlanılır; sirr qalxanı və hər şeyin silinməsi onları əhatə etmir.

## Məxfilik

- Arxiv kompüterində qalır. Antimatter internetdən yalnız yeniləmələr, skill və MCP serveri tapmaq və Gemini üçün, yalnız sən və ya Claude istəyəndə istifadə edir.
- Claude-un axtarıb tapdığı məlumat söhbətin bir hissəsinə çevrilir və istənilən başqa mətn kimi modelə gedir.
- Məxfi məlumat qalxanı geniş yayılmış məxfi məlumat növlərini tutur, hamısını yox.
- Arxiv şifrələnməyib. Fayllarını oxuya bilən hər kəs onu oxuya bilər.
- Silmək əvvəl yaratdığın ehtiyat nüsxələri və Claude Code-un öz fayllarını dəyişmir. Diskdə yer zibil qutusu boşaldılanda açılır.

## Komandalar

| Komanda | |
|---|---|
| `antimatter install` | Claude Code-a qoşmaq |
| `antimatter uninstall` | ayırmaq; arxiv qalır |
| `antimatter apps` | dəstəklənən tətbiqlər və hansıların qoşulu olduğu |
| `antimatter connect all` | tapılan bütün tətbiqləri qoşmaq |
| `antimatter disconnect all` | bütün bağlantıları çıxarmaq |
| `antimatter status` | arxivin ölçüsü və vəziyyəti |

Proqram `~/.antimatter/bin/antimatter` faylıdır. Claude üçün öz qaydalarını `~/.antimatter/rules.md` faylına yaz; onlar daxili qaydalardan üstün tutulur.

## Silmək

Antimatter-i Windows parametrlərindən sil. Bağlantılar çıxarılır, arxiv qalır. Arxivi də silmək üçün `~/.antimatter/` qovluğunu sil.

## Özün yığ

Sənə [Rust](https://rustup.rs) 1.89 və ya daha yenisi, Python 3 və [Tauri 2-nin tələbləri](https://v2.tauri.app/start/prerequisites/) lazımdır. Quraşdırıcı üçün əlavə olaraq `cargo install tauri-cli`.

```
python release.py --bundle
cargo test --workspace
```

Nəticə `dist/` qovluğundadır. Tərtibatçılar üçün ətraflı (ingilis dilində): [DEVELOPING.md](../DEVELOPING.md).

## Lisenziya

MPL-2.0. [LICENSE](../LICENSE) faylına bax.
