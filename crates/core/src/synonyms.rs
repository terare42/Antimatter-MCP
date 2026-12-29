// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

//! Words that mean the same, Turkish and English together: who searches for "araba" also wants "otomobil".
//! A short list of what people talk about with an assistant. For anything else the model asking adds its own.

/// One group a line, folded as in the index. Words of three letters or fewer are only found whole, the others
/// also with an ending. `=` stands behind one that begins other common words (para, parametre): it is found whole.
const GROUPS: &str = "\
araba otomobil oto tasit car vehicle automobile
bisiklet bike bicycle
ucak airplane aircraft
telefon phone smartphone
bilgisayar computer laptop
ekran monitor screen display
klavye keyboard
yazici printer
resim gorsel fotograf image picture photo
hata sorun ariza error bug problem issue failure
cokme cokuyor crash
duzelt onar gider fix repair
cozum solution workaround
sil kaldir temizle delete remove erase
ekle add append insert
olustur yarat uret create generate
degistir guncelle change update modify
guncelleme update upgrade
kur kurulum yukle install setup
indir download
gonder yolla send
paylas yayinla publish share release
surum versiyon version release
kaydet sakla save store
ara bul search find
calistir baslat run start launch
durdur kapat stop close
derle derleme build compile
sina= test dene
hiz hizli performans speed fast performance
yavas gecikme slow latency
guvenlik security
zafiyet vulnerability exploit
sifre parola password passphrase
anahtar key token
giris oturum login signin
kullanici user=
musteri customer client
ayar secenek setting option preference config
yedek yedekleme backup
dosya belge file document
klasor dizin folder directory
baglanti link url
baglan connect
ag network
sunucu server host
veritabani database
tablo table spreadsheet
sorgu query
islev fonksiyon function
degisken variable
kutuphane library package paket
arayuz interface gui
tasarim design layout
dugme buton button
pencere window
renk color colour
yazitipi font typeface
simge ikon icon
bildirim notification alert
ozellik feature
gorev task todo
plan= taslak draft
fikir oneri idea suggestion proposal
karar decision
neden sebep reason cause
sonuc cikti result output
soru= question
cevap yanit answer reply response
aciklama description explanation
ornek example sample
ozet summary
ceviri tercume translation
dil language
kelime sozcuk word
yazi= metin text
sayi= rakam number
liste list
harita map
takvim calendar schedule
toplanti gorusme meeting
eposta mail email
mesaj ileti message
sohbet konusma chat conversation
meslek job work=
ev konut house home apartment
okul school
ogrenci student
ogretmen hoca teacher
doktor hekim doctor physician
hastane hospital
ilac medicine drug
para= money
fiyat ucret bedel price cost= fee
fatura invoice bill
odeme payment
satin purchase buy
satis sale
indirim discount
vergi tax
banka bank
sirket firma company business
magaza dukkan store shop
urun product item
siparis order
kargo shipment delivery
seyahat gezi yolculuk travel trip journey
otel hotel
yemek food meal
tarif= recipe
muzik sarki music song
film sinema movie cinema
video klip clip=
oyun game
kitap book
haber news
";

fn entries(group: &'static str) -> impl Iterator<Item = &'static str> {
    group.split(' ').map(|e| e.trim_end_matches('='))
}

/// Endings as they stand in the index, Turkish ones first. A word may have several, one after another.
const ENDINGS: &str = "lar ler i u a e yi yu ya ye ni nu na ne si su in un nin nun da de ta te nda nde dan den tan ten \
                       ndan nden m im um n miz imiz umuz niz iniz unuz la le yla yle ki li lu siz suz lik luk me ma \
                       mek mak di du ti tu mis mus iyor uyor yor ecek acak yecek yacak s es d ed ing";

/// At most so many for one word: each costs time and a place in the answer.
const MOST: usize = 7;

fn is_ending(rest: &str) -> bool {
    rest.is_empty() || ENDINGS.split_whitespace().any(|e| rest.strip_prefix(e).is_some_and(is_ending))
}

/// Whether `word` is `entry`, alone or with an ending: arabamı, kitabın.
fn is_form(word: &str, entry: &str) -> bool {
    if word == entry {
        return true;
    }
    // An ending on a short word makes too many others: bug, bugün.
    if entry.len() < 4 {
        return entry.len() == 3 && word.strip_prefix(entry) == Some("s");
    }
    if let Some(rest) = word.strip_prefix(entry) {
        return rest.len() <= 12 && is_ending(rest);
    }
    let (start, soft) = match entry.split_at(entry.len() - 1) {
        (start, "k") => (start, 'g'),
        (start, "p") => (start, 'b'),
        (start, "t") => (start, 'd'),
        _ => return false,
    };
    let rest = word.strip_prefix(start).and_then(|r| r.strip_prefix(soft));
    rest.is_some_and(|r| r.starts_with(['i', 'u', 'a', 'e']) && r.len() <= 12 && is_ending(r))
}

/// Whether the list has the word, and what else means the same. `None`: not a word of the list.
pub(crate) fn of(word: &str) -> Option<Vec<&'static str>> {
    let mut out: Option<Vec<&'static str>> = None;
    for group in GROUPS.lines() {
        if entries(group).any(|entry| is_form(word, entry)) {
            let out = out.get_or_insert_default();
            for entry in entries(group) {
                if out.len() < MOST && !is_form(word, entry) && !out.contains(&entry) {
                    out.push(entry);
                }
            }
        }
    }
    out
}

/// How to look for a word of the list in the index.
pub(crate) fn expression(entry: &str) -> String {
    let whole = GROUPS.split([' ', '\n']).any(|e| e.strip_suffix('=') == Some(entry));
    if entry.len() < 3 {
        format!("\"{entry}\"")
    } else if entry.len() == 3 || whole {
        format!("\"{entry}\" OR \"{entry}s\"")
    } else if let Some(start) = entry.strip_suffix('p') {
        // kitap, kitabı
        format!("\"{entry}\"* OR \"{start}b\"*")
    } else if let Some(start) = entry.strip_suffix('k') {
        format!("\"{entry}\"* OR \"{start}g\"*")
    } else {
        format!("\"{entry}\"*")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::text::terms;

    #[test]
    fn the_list_is_written_as_the_index_is() {
        for group in GROUPS.lines() {
            let words: Vec<&str> = entries(group).collect();
            assert!(words.len() > 1, "{group}");
            for (i, word) in words.iter().enumerate() {
                assert_eq!(terms(word, 9), [*word], "{group}");
                assert!(!words[..i].contains(word), "{group}");
            }
        }
    }

    #[test]
    fn endings_are_seen_through_but_other_words_are_not() {
        for word in ["araba", "arabam", "arabalar", "arabasini", "arabanin", "arabadan", "arabalarimizdan"] {
            assert_eq!(of(word).unwrap()[0], "otomobil", "{word}");
        }
        assert_eq!(of("kitabin").unwrap(), ["book"]);
        assert_eq!(of("cars").unwrap()[0], "araba");
        assert!(of("vehicles").unwrap().contains(&"araba"));
        for word in ["bugun", "arabesk", "testere", "otomatik", "evet", "ever", "parazit", "planet", "walrus"] {
            assert_eq!(of(word), None, "{word}");
        }
    }

    #[test]
    fn a_word_that_begins_others_is_looked_for_whole() {
        assert_eq!(expression("ev"), "\"ev\"");
        assert_eq!(expression("para"), "\"para\" OR \"paras\"");
        assert_eq!(expression("kitap"), "\"kitap\"* OR \"kitab\"*");
        assert_eq!(expression("otomobil"), "\"otomobil\"*");
    }
}
