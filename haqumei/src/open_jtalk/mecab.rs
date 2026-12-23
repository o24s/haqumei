use haqumei_jpreprocess_dictionary::mecab::{Analysis, Worker};

use crate::{errors::HaqumeiError, open_jtalk::model::MecabModel};

#[derive(Debug)]
pub(crate) struct Mecab {
    worker: Worker,
    pub(crate) process_odoriji: bool,
}

impl Mecab {
    pub(crate) fn from_model(model: &MecabModel) -> Result<Self, HaqumeiError> {
        let model = model
            .model
            .clone()
            .ok_or(HaqumeiError::GlobalDictionaryNotInitialized)?;
        let worker = model
            .worker()
            .map_err(|e| HaqumeiError::MecabError(e.to_string()))?;
        Ok(Self {
            worker,
            process_odoriji: false,
        })
    }

    pub(crate) fn analyze(&mut self, text: &str, variants: bool) -> Result<Analysis, HaqumeiError> {
        self.resolve(text, variants, false)
            .map_err(|e| HaqumeiError::MecabError(e.to_string()))
    }

    pub(crate) fn analyze_lattice(
        &mut self,
        text: &str,
        variants: bool,
    ) -> Result<Analysis, HaqumeiError> {
        self.resolve(text, variants, true)
            .map_err(|e| HaqumeiError::MecabError(e.to_string()))
    }

    fn resolve(&mut self, text: &str, variants: bool, lattice: bool) -> std::io::Result<Analysis> {
        let mut analyze = |input: &str| {
            if lattice {
                self.worker.analyze_lattice(input)
            } else {
                self.worker.analyze(input)
            }
        };
        let mut original = analyze(text)?;
        let horizontal;
        let mut lookup = text;
        if self.process_odoriji && text.contains('〻') {
            horizontal = horizontal_iteration_marks(text, &original);
            if horizontal != text {
                original = analyze(&horizontal)?;
                lookup = &horizontal;
            }
        }
        let original =
            super::numeral_boundaries::resolve(&mut self.worker, lookup, original, lattice)?;
        if variants {
            super::kanji_variants::resolve(&mut self.worker, lookup, original, lattice)
        } else {
            Ok(original)
        }
    }
}

// 「時〻」の連濁や「時〻刻〻」の読みは、横書きの語で辞書を引くと分かる。
// 〻と々はどちらも UTF-8 で3バイトなので、解析後の区間で元の表記を取り出せる。
fn horizontal_iteration_marks(text: &str, original: &Analysis) -> String {
    let mut result = String::with_capacity(text.len());
    let mut after_kanji = false;
    for (at, mut ch) in text.char_indices() {
        if ch == '〻' && after_kanji {
            let path = &original.best_path;
            let i = path.partition_point(|&id| original.nodes[id].byte_span.end <= at);
            let registered = path.get(i).is_some_and(|&id| {
                let node = &original.nodes[id];
                node.byte_span.contains(&at) && !node.is_unknown && node.dictionary_index != 0
            });
            if !registered {
                ch = '々';
            }
        }
        result.push(ch);
        if !matches!(ch, '\u{fe00}'..='\u{fe0f}' | '\u{e0100}'..='\u{e01ef}') {
            after_kanji = crate::utils::is_kanji(ch) || ch == '々';
        }
    }
    result
}
