import requests
import json
import os
import random
from tqdm import tqdm
import langdetect

URL = "https://raw.githubusercontent.com/tencent-ailab/persona-hub/main/data/persona.jsonl"


def is_english(text):
    """Checks if the given text is in English."""
    try:
        return langdetect.detect(text) == "en"
    except langdetect.lang_detect_exception.LangDetectException:
        return False


def does_not_contain_unicode(text):
    """Checks if the text contains only ASCII characters."""
    return not any(ord(char) > 127 for char in text)


def preprocess_personas(personas):
    """Filters and processes personas based on language and character constraints."""
    personas = [
        {"persona": p["persona"].capitalize()}
        for p in tqdm(personas, desc="Filtering")
        if is_english(p["persona"]) and does_not_contain_unicode(p["persona"])
    ]

    personas = sorted(personas, key=lambda x: len(x["persona"]))[50000:]
    random.shuffle(personas)
    return personas[:100000]


response = requests.get(URL, timeout=10)
response.raise_for_status()

personas = [json.loads(line) for line in response.text.strip().split("\n")]
personas = preprocess_personas(personas)

script_dir = os.path.dirname(os.path.abspath(__file__))
output_file = os.path.join(script_dir, "dataset.jsonl")

with open(output_file, "w", encoding="utf-8") as f:
    for persona in personas:
        f.write(json.dumps(persona) + "\n")
