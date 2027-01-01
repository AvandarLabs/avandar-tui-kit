//! One-character forms of a letter and a combining mark, for Latin, Greek,
//! Cyrillic and kana.
//!
//! File names that come from a Mac hold letters and marks as separate
//! characters, and the Windows console gives the mark a cell of its own. A
//! test derives the same pairs from the Unicode data and compares.

/// A mark, the letters it joins, and what each becomes, in the same order.
type MarkRow = (char, &'static str, &'static str);

#[rustfmt::skip]
const ROWS: &[MarkRow] = &[
    ('\u{0300}', "AEIOUaeiouÜüNnЕИеиĒēŌōWwÂâĂăÊêÔô", "ÀÈÌÒÙàèìòùǛǜǸǹЀЍѐѝḔḕṐṑẀẁẦầẰằỀềỒồ"),
    ('\u{0300}', "ƠơƯưYyἀἁἈἉἐἑἘἙἠἡἨἩἰἱἸἹὀὁὈὉὐὑὙὠὡὨ", "ỜờỪừỲỳἂἃἊἋἒἓἚἛἢἣἪἫἲἳἺἻὂὃὊὋὒὓὛὢὣὪ"),
    ('\u{0300}', "ὩαεηιουωΑΕΗ᾿ϊΙ῾ϋΥ¨ΟΩ", "ὫὰὲὴὶὸὺὼᾺῈῊ῍ῒῚ῝ῢῪ῭ῸῺ"),
    ('\u{0301}', "AEIOUYaeiouyCcLlNnRrSsZzÜüGgÅåÆæ", "ÁÉÍÓÚÝáéíóúýĆćĹĺŃńŔŕŚśŹźǗǘǴǵǺǻǼǽ"),
    ('\u{0301}', "Øø¨ΑΕΗΙΟΥΩϊαεηιϋουωϒГКгкÇçĒēÏïKk", "Ǿǿ΅ΆΈΉΊΌΎΏΐάέήίΰόύώϓЃЌѓќḈḉḖḗḮḯḰḱ"),
    ('\u{0301}', "MmÕõŌōPpŨũWwÂâĂăÊêÔôƠơƯưἀἁἈἉἐἑἘἙ", "ḾḿṌṍṒṓṔṕṸṹẂẃẤấẮắẾếỐốỚớỨứἄἅἌἍἔἕἜἝ"),
    ('\u{0301}', "ἠἡἨἩἰἱἸἹὀὁὈὉὐὑὙὠὡὨὩ᾿῾", "ἤἥἬἭἴἵἼἽὄὅὌὍὔὕὝὤὥὬὭ῎῞"),
    ('\u{0302}', "AEIOUaeiouCcGgHhJjSsWwYyZzẠạẸẹỌọ", "ÂÊÎÔÛâêîôûĈĉĜĝĤĥĴĵŜŝŴŵŶŷẐẑẬậỆệỘộ"),
    ('\u{0303}', "ANOanoIiUuVvÂâĂăEeÊêÔôƠơƯưYy", "ÃÑÕãñõĨĩŨũṼṽẪẫẴẵẼẽỄễỖỗỠỡỮữỸỹ"),
    ('\u{0304}', "AaEeIiOoUuÜüÄäȦȧÆæǪǫÖöÕõȮȯYyИиУу", "ĀāĒēĪīŌōŪūǕǖǞǟǠǡǢǣǬǭȪȫȬȭȰȱȲȳӢӣӮӯ"),
    ('\u{0304}', "GgḶḷṚṛαΑιΙυΥ", "ḠḡḸḹṜṝᾱᾹῑῙῡῩ"),
    ('\u{0306}', "AaEeGgIiOoUuУИиуЖжАаЕеȨȩẠạαΑιΙυΥ", "ĂăĔĕĞğĬĭŎŏŬŭЎЙйўӁӂӐӑӖӗḜḝẶặᾰᾸῐῘῠῨ"),
    ('\u{0307}', "CcEeGgIZzAaOoBbDdFfHhMmNnPpRrSsŚ", "ĊċĖėĠġİŻżȦȧȮȯḂḃḊḋḞḟḢḣṀṁṄṅṖṗṘṙṠṡṤ"),
    ('\u{0307}', "śŠšṢṣTtWwXxYyſ", "ṥṦṧṨṩṪṫẆẇẊẋẎẏẛ"),
    ('\u{0308}', "AEIOUaeiouyYΙΥιυϒЕІеіАаӘәЖжЗзИиО", "ÄËÏÖÜäëïöüÿŸΪΫϊϋϔЁЇёїӒӓӚӛӜӝӞӟӤӥӦ"),
    ('\u{0308}', "оӨөЭэУуЧчЫыHhÕõŪūWwXxt", "ӧӪӫӬӭӰӱӴӵӸӹḦḧṎṏṺṻẄẅẌẍẗ"),
    ('\u{0309}', "AaÂâĂăEeÊêIiOoÔôƠơUuƯưYy", "ẢảẨẩẲẳẺẻỂểỈỉỎỏỔổỞởỦủỬửỶỷ"),
    ('\u{030A}', "AaUuwy", "ÅåŮůẘẙ"),
    ('\u{030B}', "OoUuУу", "ŐőŰűӲӳ"),
    ('\u{030C}', "CcDdEeLlNnRrSsTtZzAaIiOoUuÜüGgKk", "ČčĎďĚěĽľŇňŘřŠšŤťŽžǍǎǏǐǑǒǓǔǙǚǦǧǨǩ"),
    ('\u{030C}', "ƷʒjHh", "ǮǯǰȞȟ"),
    ('\u{030F}', "AaEeIiOoRrUuѴѵ", "ȀȁȄȅȈȉȌȍȐȑȔȕѶѷ"),
    ('\u{0311}', "AaEeIiOoRrUu", "ȂȃȆȇȊȋȎȏȒȓȖȗ"),
    ('\u{0313}', "αΑεΕηΗιΙοΟυωΩρ", "ἀἈἐἘἠἨἰἸὀὈὐὠὨῤ"),
    ('\u{0314}', "αΑεΕηΗιΙοΟυΥωΩρΡ", "ἁἉἑἙἡἩἱἹὁὉὑὙὡὩῥῬ"),
    ('\u{031B}', "OoUu", "ƠơƯư"),
    ('\u{0323}', "BbDdHhKkLlMmNnRrSsTtVvWwZzAaEeIi", "ḄḅḌḍḤḥḲḳḶḷṂṃṆṇṚṛṢṣṬṭṾṿẈẉẒẓẠạẸẹỊị"),
    ('\u{0323}', "OoƠơUuƯưYy", "ỌọỢợỤụỰựỴỵ"),
    ('\u{0324}', "Uu", "Ṳṳ"),
    ('\u{0325}', "Aa", "Ḁḁ"),
    ('\u{0326}', "SsTt", "ȘșȚț"),
    ('\u{0327}', "CcGgKkLlNnRrSsTtEeDdHh", "ÇçĢģĶķĻļŅņŖŗŞşŢţȨȩḐḑḨḩ"),
    ('\u{0328}', "AaEeIiUuOo", "ĄąĘęĮįŲųǪǫ"),
    ('\u{032D}', "DdEeLlNnTtUu", "ḒḓḘḙḼḽṊṋṰṱṶṷ"),
    ('\u{032E}', "Hh", "Ḫḫ"),
    ('\u{0330}', "EeIiUu", "ḚḛḬḭṴṵ"),
    ('\u{0331}', "BbDdKkLlNnRrTtZzh", "ḆḇḎḏḴḵḺḻṈṉṞṟṮṯẔẕẖ"),
    ('\u{0342}', "ἀἁἈἉἠἡἨἩἰἱἸἹὐὑὙὠὡὨὩα¨η᾿ιϊ῾υϋω", "ἆἇἎἏἦἧἮἯἶἷἾἿὖὗὟὦὧὮὯᾶ῁ῆ῏ῖῗ῟ῦῧῶ"),
    ('\u{0345}', "ἀἁἂἃἄἅἆἇἈἉἊἋἌἍἎἏἠἡἢἣἤἥἦἧἨἩἪἫἬἭἮἯ", "ᾀᾁᾂᾃᾄᾅᾆᾇᾈᾉᾊᾋᾌᾍᾎᾏᾐᾑᾒᾓᾔᾕᾖᾗᾘᾙᾚᾛᾜᾝᾞᾟ"),
    ('\u{0345}', "ὠὡὢὣὤὥὦὧὨὩὪὫὬὭὮὯὰαάᾶΑὴηήῆΗὼωώῶΩ", "ᾠᾡᾢᾣᾤᾥᾦᾧᾨᾩᾪᾫᾬᾭᾮᾯᾲᾳᾴᾷᾼῂῃῄῇῌῲῳῴῷῼ"),
    ('\u{3099}', "かきくけこさしすせそたちつてとはひふへほうゝカキクケコサシスセソ", "がぎぐげござじずぜぞだぢづでどばびぶべぼゔゞガギグゲゴザジズゼゾ"),
    ('\u{3099}', "タチツテトハヒフヘホウワヰヱヲヽ", "ダヂヅデドバビブベボヴヷヸヹヺヾ"),
    ('\u{309A}', "はひふへほハヒフヘホ", "ぱぴぷぺぽパピプペポ"),
];

/// The one character `letter` and `mark` make together.
pub(super) fn compose(letter: char, mark: char) -> Option<char> {
    ROWS.iter()
        .filter(|(row_mark, ..)| *row_mark == mark)
        .find_map(|(_, letters, composed)| {
            let position = letters.chars().position(|candidate| candidate == letter)?;
            composed.chars().nth(position)
        })
}
