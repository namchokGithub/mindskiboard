#!/usr/bin/env python3
"""Writes packs/korean/words.txt, the word list for Korean suggestions.

Usage: python3 scripts/korean-words.py
Downloads two pinned sources (about 24 MB) into a temporary folder. The result is
the same on every run. Afterwards update its SHA-256 in src/packs.rs.
"""

import hashlib
import os
import re
import subprocess
import tempfile

FREQUENCY = (
    "https://raw.githubusercontent.com/hermitdave/FrequencyWords/"
    "bd9e23103f0a7f89b4c604ecf8638e6f62ee0211/content/2018/ko/"
)
NOUNS = (
    "https://bitbucket.org/eunjeon/mecab-ko-dic/raw/"
    "d5cc28ceac00c40d9d1da32d9b205945f2904c5f/seed/"
)
SOURCES = {
    "ko_full.txt": (
        FREQUENCY,
        "a6495622eb095d1d4cf6e934199a5cb674fbba7d8179525e273e9fcd0d4ac325",
    ),
    "ko_50k.txt": (
        FREQUENCY,
        "8d00401b6728c8d6feeaa5455583c1a33408dd020aae4aa55609b25004d1d99d",
    ),
    "NNG.csv": (
        NOUNS,
        "f3b6be8daf6245ff78be128562da53e61dc3445e14d1436a5c6ada803551047e",
    ),
}
WORD = re.compile("[가-힣]{2,8}")
# Swear words, slurs and explicit words. A suggestion must not bring them up.
# Everyday words that only look alike stay, such as 전염병 and 새끼손가락.
UNWANTED = re.compile(
    "씨발|씨팔|병신|좆|존나|썅|쌍년|쌍놈|창녀|창년|지랄|빠구리|깜둥|검둥이|쪽발이|짱깨|짱개"
    "|미친년|미친놈|개자식|개소리|개년|개놈|개씹|잡년|잡놈|화냥|후레자|갈보|똥구멍|엿먹|딸딸이"
    "|씨바|쪽바리|빙신|엿같|개같|불알|잠지|후장|왜놈|빌어먹|젠장|섹스|포르노|매춘|강간|[가-힣]새끼|새끼(?!손가락|발가락|줄)"
    "|^(개새|시발(?!점)|염병|니미|닥쳐|입닥|호모|호로자|호로새|망할$|망할놈|씹새|씹할)"
)


def main():
    root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
    with tempfile.TemporaryDirectory() as folder:
        lines = {}
        for name, (url, sha256) in SOURCES.items():
            path = os.path.join(folder, name)
            command = ["curl", "-fsSL", "--max-time", "120", "-o", path, url + name]
            subprocess.run(command, check=True)
            with open(path, "rb") as file:
                data = file.read()
            actual = hashlib.sha256(data).hexdigest()
            if actual != sha256:
                raise SystemExit(f"SHA-256 mismatch for {name}: {actual}")
            lines[name] = data.decode("utf-8").splitlines()
    common = {line.split(" ")[0] for line in lines["ko_50k.txt"]}
    nouns = {line.split(",")[0] for line in lines["NNG.csv"]}
    # Subtitles rarely name everyday things: rarer words count when they are
    # nouns in the dictionary.
    words = [
        word
        for word in (line.rsplit(" ", 1)[0] for line in lines["ko_full.txt"])
        if WORD.fullmatch(word)
        and (word in common or word in nouns)
        and not UNWANTED.search(word)
    ]
    data = "".join(word + "\n" for word in words).encode("utf-8")
    with open(os.path.join(root, "packs/korean/words.txt"), "wb") as file:
        file.write(data)
    print(f"{len(words)} words, {len(data)} bytes, SHA-256 {hashlib.sha256(data).hexdigest()}")


main()
