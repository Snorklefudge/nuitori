# Badania: edycja plików maszyn i wektoryzacja (2026-12-14)

## 1. Edycja wczytanych PES/DST/JEF/EXP

Plik maszyny ma tylko wkłucia igły — kształtów w nim nie ma. Komercyjne programy odtwarzają je z ściegów:

- **Wilcom EmbroideryStudio**: przy otwieraniu domyślnie „rozpoznaje obiekty i obrysy”; dla części wzoru: Stitch Edit → Recognize Objects/Outlines.
  https://docs.wilcom.com/embroiderystudio/28/en/OnlineHelp/Quality/functions/functions-9.htm
- **Hatch 2/3**: Otwórz → Options → „Convert stitches into object shapes”.
  https://help.hatchembroidery.com/portal/en/kb/hatch/how-to-faqs/general/articles/how-to-open-stitch-file-formats-with-objects-to-edit-hatch-v2-and-v3
- **Ink/Stitch**: czyta PES/DST, ale tylko jako ściegi (ścieżki), bez odtwarzania kształtów.

**Zrobione w Nuitori** (b2b37d2): „Zamień na edytowalne kształty…” — ściegi → obraz płaskich kolorów → zwykła konwersja obrazu, tylko z nici pliku.

Możliwe ulepszenia (od najtańszego):
1. Kąt wypełnienia z oryginalnych ściegów (dominujący kierunek ściegów w każdym kształcie).
2. Rozpoznawanie typu po samych ściegach: zygzak naprzemienny = satyna (oś = środki par wkłuć, szerokość = rozpiętość), równoległe rzędy = tatami, ciąg krótkich ściegów = ścieg prosty. Tak robi Wilcom; daje wierniejszy wynik niż przez obraz.

## 2. Wektoryzacja zdjęć i logo

### Logo (płaskie kolory)
- **VTracer** (MIT, Rust, kolor) — najczęściej polecany darmowy; wymaga czystego PNG (JPEG psuje wynik). https://github.com/visioncortex/vtracer
- **Potrace** — tylko czarno-białe.
- **img2svg** (crate Rust): k-means++ w kolorze percepcyjnym + krawędzie Sobela, opcjonalnie superpiksele SLIC. https://docs.rs/crate/img2svg/0.1.9
- Najlepsza jakość komercyjnie: **Vectorizer.AI** (płatne API).
- Pomysł: przed śledzeniem logo z JPEG / małej rozdzielczości — powiększenie i odszumienie modelem **Real-ESRGAN (wersja anime)**, są gotowe pliki ONNX:
  https://huggingface.co/SceneWorks/real-esrgan-onnx

### Modele AI obraz → SVG
- **StarVector** (CVPR 2025, 8B, otwarte wagi im2svg) — generuje kod SVG. https://github.com/joanrod/star-vector
- **OmniSVG** (NeurIPS 2025, 4B/8B, Apache-2.0) — https://github.com/OmniSVG/OmniSVG
- Wniosek: za ciężkie na lokalną aplikację (GPU, gigabajty), wynik nie zawsze się renderuje — nie dla Nuitori.

### Zdjęcia
- **SAM 2** (Segment Anything) jako ONNX, w Rust przez crate `usls` / `ort` — lepsze wycięcie obiektu i podział na części niż k-means.
  https://huggingface.co/vietanhdev/segment-anything-2-onnx-models , https://docs.rs/crate/usls
- Komercyjne „photo stitch” (Wilcom, Brother PE-Design PhotoStitch / Sfumato): nakładające się warstwy ściegów zamiast płaskich plam koloru.
- Badania: synteza tekstury haftu (słownik ściegów, GAN MSEmbGAN) — to stylizacja obrazu, nie gotowe pliki maszyn.
  https://www.researchgate.net/publication/354418961

### Rekomendacja (kolejność)
1. Logo: osobna ścieżka — Real-ESRGAN anime (ONNX) → kwantyzacja do N kolorów z krawędziami → obecne śledzenie. Średni koszt, duży zysk dla logo z internetu.
2. Zdjęcia: SAM 2 do podziału na obiekty + kierunek ściegów wg gradientu obrazu (pole kierunków) w każdym obiekcie. Duży koszt.
3. Modeli LLM do SVG (StarVector/OmniSVG) nie używać — za duże.
