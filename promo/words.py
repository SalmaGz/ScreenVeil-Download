"""Records each narration line again with word timings, for syncing visuals to the voice.

Writes promo/build/voice/<id>.mp3 and promo/build/words.json ({id: [[word, start_s, end_s], ...]}).
"""
import asyncio
import json
import pathlib

import edge_tts

ROOT = pathlib.Path(__file__).parent
script = json.loads((ROOT / "script.json").read_text(encoding="utf-8"))
out = ROOT / "build" / "voice"
out.mkdir(parents=True, exist_ok=True)


async def record(line):
    text = line["text"].replace("café", "cafe")
    communicate = edge_tts.Communicate(text, script["voice"], rate=script["rate"], boundary="WordBoundary")
    words = []
    with open(out / f"{line['id']}.mp3", "wb") as audio:
        async for chunk in communicate.stream():
            if chunk["type"] == "audio":
                audio.write(chunk["data"])
            elif chunk["type"] == "WordBoundary":
                start = chunk["offset"] / 1e7
                words.append([chunk["text"], round(start, 3), round(start + chunk["duration"] / 1e7, 3)])
    return line["id"], words


async def main():
    result = {}
    for line in script["lines"]:
        key, words = await record(line)
        result[key] = words
        print(key, " ".join(f"{w}@{s:.2f}" for w, s, _ in words))
    (ROOT / "build" / "words.json").write_text(json.dumps(result, indent=1), encoding="utf-8")


asyncio.run(main())
