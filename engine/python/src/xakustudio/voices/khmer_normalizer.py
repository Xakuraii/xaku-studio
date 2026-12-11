"""Khmer-aware text normalizer, pronunciation dictionary, and sentence chunker for VoxPocket v6.3.

Implements dedicated Khmer script normalization without applying English rules to Khmer text:
- Unicode NFC normalization and invisible/obsolete character cleanup
- Project/global pronunciation dictionary substitution (names, honorifics, abbreviations)
- Traditional (ម៉ឺន/សែន) and modern Khmer number, decimal, date, time, currency, and percentage expansion
- Khmer 'ៗ' repetition expansion
- Khmer–English code-switching spacing preservation
- Sentence and Khmer-conjunction-aware chunking for long-text TTS
"""

from __future__ import annotations

import re
import unicodedata
from dataclasses import dataclass, field
from typing import Any

ONES = ["សូន្យ", "មួយ", "ពីរ", "បី", "បួន", "ប្រាំ", "ប្រាំមួយ", "ប្រាំពីរ", "ប្រាំបី", "ប្រាំបួន"]
TENS = ["", "ដប់", "ម្ភៃ", "សាមសិប", "សែសិប", "ហាសិប", "ហុកសិប", "ចិតសិប", "ប៉ែតសិប", "កៅសិប"]
MONTHS = [
    "មករា", "កុម្ភៈ", "មីនា", "មេសា", "ឧសភា", "មិថុនា",
    "កក្កដា", "សីហា", "កញ្ញា", "តុលា", "វិច្ឆិកា", "ធ្នូ",
]
KH_TO_ARABIC = str.maketrans("០១២៣៤៥៦៧៨៩", "0123456789")
INVISIBLE_CHARS = str.maketrans({
    "\ufeff": "",
    "\u200c": "",
    "\u200d": "",
    "\u00ad": "",
})

# Conjunctions / prepositions where splitting a long Khmer clause sounds natural.
BREAK_BEFORE = {
    "ដែល", "និង", "ហើយ", "ប៉ុន្តែ", "ព្រោះ", "ដើម្បី", "សម្រាប់", "ក្នុង",
    "ជាមួយនឹង", "ជាមួយ", "តែ", "ឬ", "នៅ", "ពី", "ដោយ", "តាម", "រួច",
}

_KHMER_CHAR_RE = re.compile(r"[\u1780-\u17ff]")
_LATIN_WORD_RE = re.compile(r"[A-Za-z]+(?:['’][A-Za-z]+)*")
_NUM_PATTERN = r"\d{1,3}(?:,\d{3})+(?:\.\d+)?|\d+(?:\.\d+)?"
_TOKENIZER_FN: Any = None
_TOKENIZER_CHECKED = False


@dataclass
class NormalizedResult:
    """Normalized Khmer/mixed-language text and chunked sentences."""

    normalized_text: str
    chunks: list[str]
    notes: list[str] = field(default_factory=list)


def _get_word_tokenizer() -> Any:
    global _TOKENIZER_FN, _TOKENIZER_CHECKED
    if not _TOKENIZER_CHECKED:
        _TOKENIZER_CHECKED = True
        try:
            from khmernltk import word_tokenize  # type: ignore[import-not-found]

            _TOKENIZER_FN = word_tokenize
        except Exception:  # noqa: BLE001
            _TOKENIZER_FN = None
    return _TOKENIZER_FN


def _under_1000(n: int) -> str:
    h, r = divmod(n, 100)
    t, o = divmod(r, 10)
    return (ONES[h] + "រយ" if h else "") + TENS[t] + (ONES[o] if o else "")


def number_to_khmer_words(n: int, style: str = "traditional") -> str:
    """Convert an integer into spoken Khmer words."""
    if n < 0:
        return "ដក" + number_to_khmer_words(-n, style)
    if n == 0:
        return ONES[0]
    if n >= 1_000_000:
        q, r = divmod(n, 1_000_000)
        return number_to_khmer_words(q, style) + "លាន" + (
            number_to_khmer_words(r, style) if r else ""
        )
    if style == "modern":
        k, r = divmod(n, 1000)
        return (_under_1000(k) + "ពាន់" if k else "") + (_under_1000(r) if r else "")
    sen, r = divmod(n, 100_000)
    mern, r = divmod(r, 10_000)
    poan, r = divmod(r, 1000)
    out = ""
    for count, unit in ((sen, "សែន"), (mern, "ម៉ឺន"), (poan, "ពាន់")):
        if count:
            out += ONES[count] + unit
    return out + (_under_1000(r) if r else "")


def digits_to_khmer_words(s: str) -> str:
    return "".join(ONES[int(d)] for d in s if d.isdigit())


def read_number_khmer(s: str, style: str = "traditional") -> str:
    """Convert a written numeral string (e.g. '1,250', '3.14', '012') into Khmer words."""
    clean = s.replace(",", "").strip()
    if not clean:
        return ""
    if "." in clean:
        whole, frac = clean.split(".", 1)
        whole_num = int(whole) if whole else 0
        return number_to_khmer_words(whole_num, style) + "ចុច" + digits_to_khmer_words(frac)
    if (len(clean) > 1 and clean[0] == "0") or len(clean) > 15:
        return digits_to_khmer_words(clean)
    return number_to_khmer_words(int(clean), style)


def expand_khmer_numbers_and_symbols(text: str, style: str = "traditional") -> str:
    """Expand Khmer/Arabic digits, dates, times, currencies, and percentages into Khmer words."""
    text = text.translate(KH_TO_ARABIC)

    def _date(d_str: str, m_str: str, y_str: str, orig: str) -> str:
        d, m, y = int(d_str), int(m_str), int(y_str)
        if not (1 <= m <= 12 and 1 <= d <= 31):
            return orig
        return f" ថ្ងៃទី{number_to_khmer_words(d, style)} ខែ{MONTHS[m - 1]} ឆ្នាំ{number_to_khmer_words(y, style)} "

    # ISO YYYY-MM-DD and Cambodian DD/MM/YYYY
    text = re.sub(
        r"(?:ថ្ងៃទី\s*)?(?<!\d)(\d{4})-(\d{1,2})-(\d{1,2})(?!\d)",
        lambda m: _date(m[3], m[2], m[1], m[0]),
        text,
    )
    text = re.sub(
        r"(?:ថ្ងៃទី\s*)?(?<!\d)(\d{1,2})[/.](\d{1,2})[/.](\d{4})(?!\d)",
        lambda m: _date(m[1], m[2], m[3], m[0]),
        text,
    )

    # Times HH:MM
    def _time(m: re.Match[str]) -> str:
        h, mins = int(m[1]), int(m[2])
        if h > 24 or mins > 59:
            return m[0]
        if mins == 0:
            return f"ម៉ោង{number_to_khmer_words(h, style)}"
        return f"ម៉ោង{number_to_khmer_words(h, style)} {number_to_khmer_words(mins, style)}នាទី"

    text = re.sub(r"(?:ម៉ោង\s*)?(?<!\d)(\d{1,2}):(\d{2})(?!\d)", _time, text)

    # Currencies
    text = re.sub(
        rf"\$\s*({_NUM_PATTERN})",
        lambda m: f"{read_number_khmer(m[1], style)} ដុល្លារ",
        text,
    )
    text = re.sub(
        rf"({_NUM_PATTERN})\s*(?:USD|\$)",
        lambda m: f"{read_number_khmer(m[1], style)} ដុល្លារ",
        text,
        flags=re.IGNORECASE,
    )
    text = re.sub(
        rf"៛\s*({_NUM_PATTERN})|({_NUM_PATTERN})\s*៛",
        lambda m: f"{read_number_khmer(m[1] or m[2], style)} រៀល",
        text,
    )
    text = re.sub(
        rf"¥\s*({_NUM_PATTERN})|({_NUM_PATTERN})\s*¥",
        lambda m: f"{read_number_khmer(m[1] or m[2], style)} យ៉េន",
        text,
    )
    text = re.sub(
        rf"€\s*({_NUM_PATTERN})|({_NUM_PATTERN})\s*€",
        lambda m: f"{read_number_khmer(m[1] or m[2], style)} អឺរ៉ូ",
        text,
    )

    # Percentages
    text = re.sub(
        rf"({_NUM_PATTERN})\s*%",
        lambda m: f"{read_number_khmer(m[1], style)} ភាគរយ",
        text,
    )

    # Negative and remaining numerals
    text = re.sub(
        rf"-({_NUM_PATTERN})",
        lambda m: f"ដក {read_number_khmer(m[1], style)}",
        text,
    )
    text = re.sub(
        rf"({_NUM_PATTERN})",
        lambda m: read_number_khmer(m[1], style),
        text,
    )
    return text


def expand_khmer_repeats(text: str) -> str:
    """Expand Khmer repetition mark 'ៗ' by repeating the preceding Khmer word when safe."""
    # Replace `<khmer_token>ៗ` (with optional space before ៗ) -> `<khmer_token> <khmer_token>`
    return re.sub(r"([\u1780-\u17dd]+)\s*ៗ", r"\1 \1", text)


def apply_pronunciation_dictionary(
    text: str, entries: list[dict[str, Any]] | None
) -> tuple[str, list[str]]:
    """Apply user-defined pronunciation dictionary replacements (longest term first)."""
    if not entries:
        return text, []
    notes: list[str] = []
    active = [
        e
        for e in entries
        if bool(e.get("enabled", True))
        and str(e.get("term") or "").strip()
        and str(e.get("replacement") or "").strip()
    ]
    active.sort(key=lambda e: len(str(e["term"])), reverse=True)

    out = text
    for entry in active:
        term = str(entry["term"]).strip()
        repl = str(entry["replacement"]).strip()
        if re.fullmatch(r"[A-Za-z0-9_.-]+", term):
            pattern = re.compile(rf"(?<![A-Za-z0-9]){re.escape(term)}(?![A-Za-z0-9])", re.IGNORECASE)
        else:
            pattern = re.compile(re.escape(term))
        new_out, count = pattern.subn(repl, out)
        if count > 0:
            notes.append(f"lexicon:{term}->{repl} ({count}x)")
            out = new_out
    return out, notes


def tokenize_khmer_words(text: str) -> list[str]:
    """Tokenize Khmer/mixed text preserving trailing spaces after Latin words."""
    tok = _get_word_tokenizer()
    if tok is None:
        return re.findall(r"[\u1780-\u17ff]+|[A-Za-z0-9']+|\s+|[^\s]", text)
    out: list[str] = []
    for w in tok(text):
        if not w.strip():
            if out:
                out[-1] = out[-1].rstrip() + " "
        else:
            out.append(w)
    return out


def split_long_khmer_sentence(sentence: str, max_chars: int = 400) -> list[str]:
    """Split a sentence over `max_chars` at natural Khmer conjunction boundaries."""
    m = re.match(r"^(.*?)([។?!.]*)$", sentence.strip(), re.DOTALL)
    if not m:
        return [sentence.strip()] if sentence.strip() else []
    body, end = m.groups()
    if len(body) <= max_chars:
        return [sentence.strip()]

    ws = tokenize_khmer_words(body)
    out: list[str] = []
    cur: list[str] = []
    for i, w in enumerate(ws):
        size = sum(len(x) for x in cur)
        rest_len = sum(len(x) for x in ws[i:])
        should_break = size + len(w) > max_chars or (
            size >= 45 and w.strip() in BREAK_BEFORE and rest_len > 20
        )
        if cur and should_break:
            piece = "".join(cur).strip()
            if piece:
                out.append(piece)
            cur = []
        cur.append(w)
    if cur:
        piece = "".join(cur).strip()
        if piece:
            out.append(piece)
    if out and end:
        out[-1] = out[-1] + end
    return out


def normalize_for_voxpocket(
    text: str,
    *,
    number_style: str = "traditional",
    pronunciation_entries: list[dict[str, Any]] | None = None,
    max_chunk_chars: int = 400,
) -> NormalizedResult:
    """Normalize Khmer, English, or mixed Khmer-English text and split into TTS chunks."""
    raw = unicodedata.normalize("NFC", text or "").translate(INVISIBLE_CHARS).strip()
    if not raw:
        return NormalizedResult(normalized_text="", chunks=[], notes=[])

    notes: list[str] = []
    # Apply pronunciation dictionary before number expansion so custom acronyms/codes win.
    work, lex_notes = apply_pronunciation_dictionary(raw, pronunciation_entries)
    notes.extend(lex_notes)

    has_khmer = bool(_KHMER_CHAR_RE.search(work))
    if not has_khmer:
        # Pure English/Latin: keep clean ASCII/punctuation spacing and split by sentence.
        clean_en = re.sub(r"\s+", " ", work).strip()
        raw_sents = [s.strip() for s in re.findall(r"[^.!?\n]+[.!?]*", clean_en) if s.strip()]
        chunks: list[str] = []
        for s in raw_sents:
            chunks.extend(split_long_khmer_sentence(s, max_chars=max_chunk_chars))
        return NormalizedResult(normalized_text=clean_en, chunks=chunks or [clean_en], notes=notes)

    work = expand_khmer_repeats(work)
    work = expand_khmer_numbers_and_symbols(work, style=number_style)
    # Normalize Khmer sentence delimiter variations and collapse redundant spaces
    work = work.replace("។ល។", " ជាដើម។ ").replace("៕", "។")
    # Remove spaces between adjacent Khmer letters while keeping spaces around Latin words
    work = re.sub(r"(?<=[\u1780-\u17ff])\s+(?=[\u1780-\u17ff])", "", work)
    work = re.sub(r"\s{2,}", " ", work).strip()

    # Split into sentence parts keeping delimiter
    parts = re.split(r"([។?!]+|\n+)", work)
    sentences: list[str] = []
    for idx in range(0, len(parts), 2):
        body = parts[idx].strip()
        delim = parts[idx + 1] if idx + 1 < len(parts) else ""
        if not body:
            continue
        end = "?" if "?" in delim else "!" if "!" in delim else ("។" if _KHMER_CHAR_RE.search(body) else ".")
        sentences.append(body + end)

    chunks = []
    for s in sentences:
        chunks.extend(split_long_khmer_sentence(s, max_chars=max_chunk_chars))

    return NormalizedResult(
        normalized_text=work,
        chunks=chunks or [work],
        notes=notes,
    )
