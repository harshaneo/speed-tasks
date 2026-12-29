//! Whose an address on the internet is: which company, and in which country it is registered. It comes from a list that
//! lies on this PC (iptoasn.com, free for everybody), so nobody hears which addresses are looked up.

use std::net::IpAddr;

pub const HOST: &str = "iptoasn.com";
pub const PATH: &str = "/data/ip2asn-combined.tsv.gz";

#[derive(Clone, Debug, PartialEq)]
pub struct Owner {
    pub name: String,
    /// Two letters, or empty.
    pub country: String,
}

/// From where to where, and the owner. The first half of a long address is enough: nobody owns less.
type Piece = (u64, u64, u32);

#[derive(Default)]
pub struct List {
    four: Vec<Piece>,
    six: Vec<Piece>,
    owners: Vec<Owner>,
}

fn half(at: IpAddr) -> (bool, u64) {
    match at {
        IpAddr::V4(a) => (false, u32::from(a).into()),
        IpAddr::V6(a) => match a.to_ipv4_mapped() {
            Some(a) => (false, u32::from(a).into()),
            None => (true, (u128::from(a) >> 64) as u64),
        },
    }
}

/// "GOOGLE - Google LLC" is what stands there. The second part is what people say.
fn plain(name: &str) -> String {
    // A sign stands in front: "CLOUDFLARENET - Cloudflare, Inc." or, from Europe, "ESET-AS ESET, spol. s r.o.".
    let mut name = name.split_once(" - ").or_else(|| name.split_once(' ')).map_or(name, |n| n.1).trim();
    // What kind of company it is says nothing to a reader.
    const KINDS: [&str; 36] = [
        "inc.", "inc", "llc", "l.l.c.", "ltd.", "ltd", "limited", "gmbh", "corporation", "corp.", "corp", "co.", "b.v.", "bv", "s.a.", "sa", "ab", "ag", "as", "a/s", "pte.", "pte", "pbc", "plc", "srl", "s.r.l.", "s.p.a.", "spa", "sas", "s.r.o.", "a.s.",
        "spol. s r.o.", "sp. z o.o.", "d.o.o.", "ltda", "oy",
    ];
    while let Some(short) = KINDS.iter().find_map(|kind| {
        let at = name.len().checked_sub(kind.len())?;
        let short = name.get(..at).filter(|_| name[at..].eq_ignore_ascii_case(kind))?;
        Some(short.trim_end_matches([' ', ','])).filter(|s| !s.is_empty() && s.len() < short.len())
    }) {
        name = short;
    }
    // Only a short sign: easier to read with small letters.
    if name.len() > 4 && !name.contains(' ') && name.chars().all(|c| c.is_ascii_uppercase() || c == '-') {
        let name = name.trim_end_matches("-AS").trim_end_matches("-NET").to_lowercase();
        return name[..1].to_uppercase() + &name[1..];
    }
    name.to_string()
}

impl List {
    pub fn read(text: &str) -> List {
        let mut list = List::default();
        let mut known = std::collections::HashMap::new();
        for line in text.lines() {
            let mut parts = line.split('\t');
            let (Some(from), Some(to), Some(number), Some(country), Some(name)) = (parts.next(), parts.next(), parts.next(), parts.next(), parts.next()) else { continue };
            let (Ok(from), Ok(to)) = (from.parse(), to.parse()) else { continue };
            if number == "0" {
                continue; // belongs to nobody
            }
            let owner = *known.entry((number, country)).or_insert_with(|| {
                list.owners.push(Owner { name: plain(name), country: if country.len() == 2 { country.into() } else { String::new() } });
                list.owners.len() as u32 - 1
            });
            let ((long, from), (_, to)) = (half(from), half(to));
            if long { &mut list.six } else { &mut list.four }.push((from, to, owner));
        }
        for all in [&mut list.four, &mut list.six] {
            all.sort_unstable();
            all.shrink_to_fit();
        }
        list
    }

    pub fn is_empty(&self) -> bool {
        self.four.is_empty()
    }

    pub fn len(&self) -> usize {
        self.four.len() + self.six.len()
    }

    pub fn of(&self, at: IpAddr) -> Option<&Owner> {
        let (long, at) = half(at);
        let all = if long { &self.six } else { &self.four };
        let piece = all[..all.partition_point(|p| p.0 <= at)].last().filter(|p| p.1 >= at)?;
        self.owners.get(piece.2 as usize)
    }
}

/// In this house, or this PC itself.
pub fn is_near(at: IpAddr) -> bool {
    match at {
        IpAddr::V4(a) => a.is_private() || a.is_loopback() || a.is_link_local() || a.is_unspecified() || a.is_broadcast() || a.is_multicast(),
        IpAddr::V6(a) => a.to_ipv4_mapped().map_or(a.is_loopback() || a.is_unspecified() || a.is_multicast() || matches!(a.segments()[0] & 0xFFC0, 0xFE80) || a.segments()[0] & 0xFE00 == 0xFC00, |a| is_near(a.into())),
    }
}

/// The company behind a name such as `r3.googlevideo.com`, for the big ones, or the last two parts of the name.
pub fn by_name(name: &str) -> String {
    const KNOWN: [(&str, &str); 44] = [
        ("google.com", "Google"), ("1e100.net", "Google"), ("googlevideo.com", "Google"), ("gstatic.com", "Google"), ("googleapis.com", "Google"), ("youtube.com", "Google"), ("ytimg.com", "Google"), ("gvt1.com", "Google"), ("doubleclick.net", "Google"), ("googleusercontent.com", "Google"),
        ("microsoft.com", "Microsoft"), ("windows.com", "Microsoft"), ("windows.net", "Microsoft"), ("windowsupdate.com", "Microsoft"), ("office.com", "Microsoft"), ("live.com", "Microsoft"), ("msedge.net", "Microsoft"), ("azure.com", "Microsoft"), ("bing.com", "Microsoft"), ("skype.com", "Microsoft"), ("github.com", "GitHub"),
        ("facebook.com", "Meta"), ("fbcdn.net", "Meta"), ("instagram.com", "Meta"), ("whatsapp.net", "Meta"), ("whatsapp.com", "Meta"),
        ("amazon.com", "Amazon"), ("amazonaws.com", "Amazon"), ("cloudfront.net", "Amazon"), ("apple.com", "Apple"), ("icloud.com", "Apple"),
        ("akamai.net", "Akamai"), ("akamaiedge.net", "Akamai"), ("cloudflare.com", "Cloudflare"), ("fastly.net", "Fastly"), ("steampowered.com", "Valve"), ("steamserver.net", "Valve"),
        ("anthropic.com", "Anthropic"), ("claude.ai", "Anthropic"), ("openai.com", "OpenAI"), ("discord.gg", "Discord"), ("eset.com", "ESET"), ("malwarebytes.com", "Malwarebytes"), ("opera.com", "Opera"),
    ];
    let name = name.trim_end_matches('.').to_lowercase();
    let is = |end: &str| name == end || name.strip_suffix(end).is_some_and(|rest| rest.ends_with('.'));
    if let Some((_, who)) = KNOWN.iter().find(|k| is(k.0)) {
        return who.to_string();
    }
    let parts: Vec<&str> = name.split('.').collect();
    // In "example.co.uk" three parts belong together.
    let many = if parts.len() > 2 && parts[parts.len() - 1].len() == 2 && parts[parts.len() - 2].len() <= 3 { 3 } else { 2 };
    parts[parts.len().saturating_sub(many)..].join(".")
}

pub fn country(code: &str) -> &str {
    const NAMES: [(&str, &str); 98] = [
        ("AE", "United Arab Emirates"), ("AL", "Albania"), ("AM", "Armenia"), ("AR", "Argentina"), ("AT", "Austria"), ("AU", "Australia"), ("AZ", "Azerbaijan"), ("BA", "Bosnia"), ("BD", "Bangladesh"), ("BE", "Belgium"), ("BG", "Bulgaria"), ("BH", "Bahrain"), ("BR", "Brazil"), ("BY", "Belarus"),
        ("CA", "Canada"), ("CH", "Switzerland"), ("CL", "Chile"), ("CN", "China"), ("CO", "Colombia"), ("CR", "Costa Rica"), ("CY", "Cyprus"), ("CZ", "Czechia"), ("DE", "Germany"), ("DK", "Denmark"), ("DZ", "Algeria"), ("EC", "Ecuador"), ("EE", "Estonia"), ("EG", "Egypt"), ("ES", "Spain"), ("EU", "Europe"),
        ("FI", "Finland"), ("FR", "France"), ("GB", "United Kingdom"), ("GE", "Georgia"), ("GH", "Ghana"), ("GR", "Greece"), ("HK", "Hong Kong"), ("HR", "Croatia"), ("HU", "Hungary"), ("ID", "Indonesia"), ("IE", "Ireland"), ("IL", "Israel"), ("IN", "India"), ("IQ", "Iraq"), ("IR", "Iran"), ("IS", "Iceland"), ("IT", "Italy"),
        ("JO", "Jordan"), ("JP", "Japan"), ("KE", "Kenya"), ("KG", "Kyrgyzstan"), ("KH", "Cambodia"), ("KP", "North Korea"), ("KR", "South Korea"), ("KW", "Kuwait"), ("KZ", "Kazakhstan"), ("LB", "Lebanon"), ("LK", "Sri Lanka"), ("LT", "Lithuania"), ("LU", "Luxembourg"), ("LV", "Latvia"), ("MA", "Morocco"), ("MD", "Moldova"),
        ("MT", "Malta"), ("MX", "Mexico"), ("MY", "Malaysia"), ("NG", "Nigeria"), ("NL", "Netherlands"), ("NO", "Norway"), ("NP", "Nepal"), ("NZ", "New Zealand"), ("OM", "Oman"), ("PA", "Panama"), ("PE", "Peru"), ("PH", "Philippines"), ("PK", "Pakistan"), ("PL", "Poland"), ("PT", "Portugal"), ("QA", "Qatar"), ("RO", "Romania"),
        ("RS", "Serbia"), ("RU", "Russia"), ("SA", "Saudi Arabia"), ("SC", "Seychelles"), ("SE", "Sweden"), ("SG", "Singapore"), ("SI", "Slovenia"), ("SK", "Slovakia"), ("SY", "Syria"), ("TH", "Thailand"), ("TN", "Tunisia"), ("TR", "Turkey"), ("TW", "Taiwan"), ("UA", "Ukraine"), ("US", "United States"), ("UZ", "Uzbekistan"),
        ("VN", "Vietnam"), ("ZA", "South Africa"),
    ];
    NAMES.iter().find(|n| n.0 == code).map_or(code, |n| n.1)
}

/// What a door number is usually for.
pub fn door(port: u16) -> &'static str {
    match port {
        80 => "web, not encrypted", 443 => "web, encrypted", 53 => "names", 853 => "names, encrypted", 21 => "file transfer, not encrypted", 22 => "remote commands", 23 => "remote commands, not encrypted",
        25 | 465 | 587 => "sends mail", 110 | 143 => "mail, not encrypted", 993 | 995 => "mail", 445 | 139 => "shared folders", 3389 => "remote desktop", 5900..=5903 => "remote screen", 5222 | 5223 | 5228 => "messages",
        1080 | 3128 | 9050 => "goes through another PC", 3333 | 4444 | 14444 => "often used by hidden miners and break-ins", 6660..=6669 | 6697 => "chat rooms, also used to control infected PCs", _ => "",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_owner() {
        // Made up, in the form of the real list.
        let list = List::read("1.0.0.0\t1.0.0.255\t13335\tUS\tCLOUDFLARENET - Cloudflare, Inc.\n1.0.1.0\t1.0.3.255\t0\tNone\tNot routed\n5.0.0.0\t5.255.255.255\t99\tDE\tEXAMPLE-AS\n2001:db8::\t2001:db8:ffff:ffff:ffff:ffff:ffff:ffff\t7\tSE\tTEST - Test AB\nbroken line\n");
        let of = |a: &str| list.of(a.parse().unwrap()).map(|o| (o.name.as_str(), o.country.as_str()));
        assert_eq!(of("1.0.0.7"), Some(("Cloudflare", "US")));
        assert_eq!((of("1.0.2.7"), of("9.9.9.9"), of("0.0.0.1")), (None, None, None));
        assert_eq!(of("5.9.1.1"), Some(("Example", "DE")));
        assert_eq!((of("2001:db8:1::5"), of("::ffff:1.0.0.9")), (Some(("Test", "SE")), Some(("Cloudflare", "US"))));
    }

    #[test]
    fn names_are_plain() {
        let all = [("ESET-AS ESET, spol. s r.o.", "ESET"), ("AS1 - Anthropic, PBC", "Anthropic"), ("GOOGLE - Google LLC", "Google"), ("HETZNER-AS Hetzner Online GmbH", "Hetzner Online"), ("X - Some Pte. Ltd.", "Some"), ("BIG - Christmas", "Christmas"), ("A-AS Łódź", "Łódź"), ("B-AS AB", "AB"), ("SOLO-AS", "Solo"), ("", "")];
        for (long, short) in all {
            assert_eq!(plain(long), short);
        }
    }

    #[test]
    fn names_and_places() {
        assert_eq!([by_name("r3---sn.googlevideo.com"), by_name("notgoogle.com"), by_name("a.b.example.co.uk"), by_name("x.example.org.")], ["Google", "notgoogle.com", "example.co.uk", "example.org"]);
        assert_eq!((country("DE"), country("XX")), ("Germany", "XX"));
        let near = |a: &str| is_near(a.parse().unwrap());
        assert!(near("192.168.1.4") && near("::1") && near("fe80::1") && near("::ffff:10.0.0.1") && !near("8.8.8.8") && !near("2001:db8::1"));
    }
}
