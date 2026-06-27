//! [`PinyinSegmentor`] for splitting pinyin text into syllables.
//!
//! Uses a static list of ~410 valid Mandarin pinyin syllables and a greedy
//! longest-match strategy (max 6 chars per syllable). Characters that do
//! not form valid pinyin are emitted as single-character segments.

use super::Component;
use crate::candidate::Segment;
use crate::component::segmentor::Segmentor;
use crate::context::Context;
use crate::session::Session;

/// Static list of ~410 valid Mandarin pinyin syllables used for greedy
/// longest-match segmentation.
const VALID_PINYIN: &[&str] = &[
    "a", "ai", "an", "ang", "ao", "ba", "bai", "ban", "bang", "bao", "bei", "ben", "beng", "bi",
    "bian", "biao", "bie", "bin", "bing", "bo", "bu", "ca", "cai", "can", "cang", "cao", "ce",
    "cen", "ceng", "cha", "chai", "chan", "chang", "chao", "che", "chen", "cheng", "chi", "chong",
    "chou", "chu", "chua", "chuai", "chuan", "chuang", "chui", "chun", "chuo", "ci", "cong", "cou",
    "cu", "cuan", "cui", "cun", "cuo", "da", "dai", "dan", "dang", "dao", "de", "dei", "den",
    "deng", "di", "dia", "dian", "diao", "die", "ding", "diu", "dong", "dou", "du", "duan", "dui",
    "dun", "duo", "e", "ei", "en", "eng", "er", "fa", "fan", "fang", "fei", "fen", "feng", "fo",
    "fou", "fu", "ga", "gai", "gan", "gang", "gao", "ge", "gei", "gen", "geng", "gong", "gou",
    "gu", "gua", "guai", "guan", "guang", "gui", "gun", "guo", "ha", "hai", "han", "hang", "hao",
    "he", "hei", "hen", "heng", "hong", "hou", "hu", "hua", "huai", "huan", "huang", "hui", "hun",
    "huo", "ji", "jia", "jian", "jiang", "jiao", "jie", "jin", "jing", "jiong", "jiu", "ju",
    "juan", "jue", "jun", "ka", "kai", "kan", "kang", "kao", "ke", "kei", "ken", "keng", "kong",
    "kou", "ku", "kua", "kuai", "kuan", "kuang", "kui", "kun", "kuo", "la", "lai", "lan", "lang",
    "lao", "le", "lei", "leng", "li", "lia", "lian", "liang", "liao", "lie", "lin", "ling", "liu",
    "lo", "long", "lou", "lu", "luan", "lun", "luo", "lv", "lve", "ma", "mai", "man", "mang",
    "mao", "me", "mei", "men", "meng", "mi", "mian", "miao", "mie", "min", "ming", "miu", "mo",
    "mou", "mu", "na", "nai", "nan", "nang", "nao", "ne", "nei", "nen", "neng", "ni", "nian",
    "niang", "niao", "nie", "nin", "ning", "niu", "nong", "nu", "nuan", "nun", "nuo", "nv", "nve",
    "o", "ou", "pa", "pai", "pan", "pang", "pao", "pei", "pen", "peng", "pi", "pian", "piao",
    "pie", "pin", "ping", "po", "pou", "pu", "qi", "qia", "qian", "qiang", "qiao", "qie", "qin",
    "qing", "qiong", "qiu", "qu", "quan", "que", "qun", "ran", "rang", "rao", "re", "ren", "reng",
    "ri", "rong", "rou", "ru", "rua", "ruan", "rui", "run", "ruo", "sa", "sai", "san", "sang",
    "sao", "se", "sen", "seng", "sha", "shai", "shan", "shang", "shao", "she", "shei", "shen",
    "sheng", "shi", "shou", "shu", "shua", "shuai", "shuan", "shuang", "shui", "shun", "shuo",
    "si", "song", "sou", "su", "suan", "sui", "sun", "suo", "ta", "tai", "tan", "tang", "tao",
    "te", "teng", "ti", "tian", "tiao", "tie", "ting", "tong", "tou", "tu", "tuan", "tui", "tun",
    "tuo", "wa", "wai", "wan", "wang", "wei", "wen", "weng", "wo", "wu", "xi", "xia", "xian",
    "xiang", "xiao", "xie", "xin", "xing", "xiong", "xiu", "xu", "xuan", "xue", "xun", "ya", "yan",
    "yang", "yao", "ye", "yi", "yin", "ying", "yo", "yong", "you", "yu", "yuan", "yue", "yun",
    "za", "zai", "zan", "zang", "zao", "ze", "zei", "zen", "zeng", "zha", "zhai", "zhan", "zhang",
    "zhao", "zhe", "zhei", "zhen", "zheng", "zhi", "zhong", "zhou", "zhu", "zhua", "zhuai",
    "zhuan", "zhuang", "zhui", "zhun", "zhuo", "zi", "zong", "zou", "zu", "zuan", "zui", "zun",
    "zuo",
];

/// Maximum number of ASCII characters in a single pinyin syllable.
const MAX_SYLLABLE_LEN: usize = 6;

/// A segmentor that splits composing text into pinyin syllables using
/// greedy longest-match against a static list of valid syllables.
#[derive(Debug)]
pub struct PinyinSegmentor;

impl PinyinSegmentor {
    /// Create a new `PinyinSegmentor`.
    pub fn new() -> Self {
        Self
    }
}

impl Default for PinyinSegmentor {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for PinyinSegmentor {
    fn name(&self) -> &'static str {
        "pinyin_segmentor"
    }
}

impl Segmentor for PinyinSegmentor {
    fn segment(&self, _ctx: &Context, session: &Session) -> Vec<Segment> {
        let text = &session.composing;
        if text.is_empty() {
            return Vec::new();
        }

        let mut segments = Vec::new();
        let mut pos = 0;
        let chars: Vec<char> = text.chars().collect();

        while pos < chars.len() {
            let mut matched = false;
            let max_len = MAX_SYLLABLE_LEN.min(chars.len() - pos);
            for len in (1..=max_len).rev() {
                let syl: String = chars[pos..pos + len].iter().collect();
                if VALID_PINYIN.contains(&syl.as_str()) {
                    segments.push(Segment {
                        start: pos,
                        end: pos + len,
                        text: syl,
                    });
                    pos += len;
                    matched = true;
                    break;
                }
            }
            if !matched {
                segments.push(Segment {
                    start: pos,
                    end: pos + 1,
                    text: chars[pos].to_string(),
                });
                pos += 1;
            }
        }

        segments
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::schema::{EngineConfig, Schema, SchemaMeta};
    use std::collections::HashMap;
    use std::path::PathBuf;

    fn dummy_ctx() -> Context {
        Context::new(
            Schema {
                meta: SchemaMeta {
                    schema_id: "test".into(),
                    name: "Test".into(),
                    version: None,
                },
                engine: EngineConfig {
                    processors: vec![],
                    segmentors: vec![],
                    translators: vec![],
                },
                switches: HashMap::new(),
                translator_configs: HashMap::new(),
            },
            PathBuf::from("/tmp"),
        )
    }

    #[test]
    fn test_segment_empty() {
        let segmentor = PinyinSegmentor::new();
        let session = Session::new();
        let segments = segmentor.segment(&dummy_ctx(), &session);
        assert!(segments.is_empty());
    }

    #[test]
    fn test_segment_single_syllable() {
        let segmentor = PinyinSegmentor::new();
        let mut session = Session::new();
        session.composing = "ni".into();
        let segments = segmentor.segment(&dummy_ctx(), &session);
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text, "ni");
        assert_eq!(segments[0].start, 0);
        assert_eq!(segments[0].end, 2);
    }

    #[test]
    fn test_segment_multiple_syllables() {
        let segmentor = PinyinSegmentor::new();
        let mut session = Session::new();
        session.composing = "nihao".into();
        let segments = segmentor.segment(&dummy_ctx(), &session);
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].text, "ni");
        assert_eq!(segments[1].text, "hao");
    }

    #[test]
    fn test_segment_greedy_longest() {
        let segmentor = PinyinSegmentor::new();
        let mut session = Session::new();
        // "chang" is in VALID_PINYIN, "cha" is also valid but "chang" should be preferred (longer)
        session.composing = "chang".into();
        let segments = segmentor.segment(&dummy_ctx(), &session);
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text, "chang");
    }

    #[test]
    fn test_segment_greedy_longer_over_shorter() {
        let segmentor = PinyinSegmentor::new();
        let mut session = Session::new();
        // "zhan" and "zhang" are both valid, "zhang" should be preferred
        session.composing = "zhang".into();
        let segments = segmentor.segment(&dummy_ctx(), &session);
        assert_eq!(segments.len(), 1);
        assert_eq!(segments[0].text, "zhang");
    }

    #[test]
    fn test_segment_non_pinyin_fallback() {
        let segmentor = PinyinSegmentor::new();
        let mut session = Session::new();
        session.composing = "wxx".into();
        let segments = segmentor.segment(&dummy_ctx(), &session);
        // "w" is valid (in list: "wa", "wo", "wu"... but "w" alone is not)
        // Actually checking... "w" is NOT in VALID_PINYIN. So each char should be single-char fallback.
        assert_eq!(segments.len(), 3);
        assert_eq!(segments[0].text, "w");
        assert_eq!(segments[1].text, "x");
        assert_eq!(segments[2].text, "x");
    }

    #[test]
    fn test_segment_mixed_valid_and_invalid() {
        let segmentor = PinyinSegmentor::new();
        let mut session = Session::new();
        session.composing = "nixx".into();
        let segments = segmentor.segment(&dummy_ctx(), &session);
        assert_eq!(segments.len(), 3);
        assert_eq!(segments[0].text, "ni");
        assert_eq!(segments[1].text, "x");
        assert_eq!(segments[2].text, "x");
    }

    #[test]
    fn test_segment_nixx() {
        let segmentor = PinyinSegmentor::new();
        let mut session = Session::new();
        session.composing = "nixx".into();
        let segments = segmentor.segment(&dummy_ctx(), &session);
        assert_eq!(segments.len(), 3);
        assert_eq!(segments[0].text, "ni");
        assert_eq!(segments[1].text, "x");
        assert_eq!(segments[2].text, "x");
    }

    #[test]
    fn test_segment_longer_than_max() {
        let segmentor = PinyinSegmentor::new();
        let mut session = Session::new();
        session.composing = "abcdefgh".into();
        let segments = segmentor.segment(&dummy_ctx(), &session);
        // "a" and "de" are valid pinyin; others fall back to single chars
        // Segments: "a" (1), "b" (1), "c" (1), "de" (2), "f" (1), "g" (1), "h" (1) = 7
        assert_eq!(segments.len(), 7);
        assert_eq!(segments[0].text, "a");
        assert_eq!(segments[3].text, "de");
    }

    #[test]
    fn test_segment_pinyin_prefix_vs_longer() {
        let segmentor = PinyinSegmentor::new();
        let mut session = Session::new();
        // "zhan" is a prefix of "zhang"; greedy should pick "zhang" if it's valid
        session.composing = "zhang".into();
        let segments = segmentor.segment(&dummy_ctx(), &session);
        assert_eq!(segments[0].text, "zhang");
    }

    #[test]
    fn test_segment_component_name() {
        let segmentor = PinyinSegmentor::new();
        assert_eq!(segmentor.name(), "pinyin_segmentor");
    }

    #[test]
    fn test_segment_max_syllable_len() {
        assert_eq!(MAX_SYLLABLE_LEN, 6);
    }
}
