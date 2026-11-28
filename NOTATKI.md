# Haft — notatki projektu

Program do zamiany zdjęć i plików SVG na pliki `.pes` dla Brother Innov-is NV880E (nici Madeira Polyneon).

## Uruchamianie
- Program: `src-tauri\target\release\haft.exe` (można przeciągnąć plik na ikonę albo na okno).
- Budowanie (po zmianach w kodzie; program musi być zamknięty):
  `npx tauri build --no-bundle` w folderze `E:\AI\haft`.
- Tryb deweloperski z podglądem zmian na żywo: `npm run tauri dev`.

## Stan na 21.11.2026
- Zapis PES sprawdzony na maszynie (wymiary, kolory, wyśrodkowanie OK).
- Zdjęcia: redukcja do N nici z „Moich nici”, usuwanie tła (pipeta), min. detal.
- SVG: wypełnienia, obrysy (ścieg prosty / satyna), tekst → krzywe, wycinanie zakrytych części.
- Zaznaczenie (zdjęcia): różdżka i lasso na oryginale, Shift dodaje, Alt odejmuje, Odwróć, A czyści, Ctrl+I odwraca; wyszywany tylko zaznaczony obszar.
- Nawigacja jak w Blenderze: kółko, środkowy przycisk (przesuwanie), Ctrl+środkowy (zoom), Home, Num ./+/-/1/2/4/8; oryginał też ma zoom.
- Cofanie/ponawianie (Ctrl+Z / Ctrl+Shift+Z): ustawienia, zaznaczenie, zmiany obiektów; historia w backendzie (limit kroków + 512 MB).
- Ustawienia (Ctrl+,): nawigacja, liczba kroków cofania, edytowalne skróty (domyślne z Blendera 5.2 użytkownika).
- Projekt .haft (Ctrl+S / Ctrl+Shift+S, otwieranie jak obrazów): JSON z osadzonym oryginałem, ustawieniami, zaznaczeniem i obiektami (maski PNG / linie, nić, ścieg, kąt, widoczność). Opis formatu: src-tauri/src/project.rs. Eksport PES: F5 (jak eksport FBX w Blenderze).
- Obiekty: lista z widocznością, kolejnością, nicią i rodzajem ściegu na obiekt.
- Ściegi: Auto (satyna dla napisów), Tatami, Konturowe, Gradient, Sierść, Kratka, Satyna, Prosty.
- UI w stylu Blendera (Tauri + Svelte): podgląd na żywo, tryb „Obok” (oryginał obok haftu), skala 1:1 po kalibracji kartą, cennik, karta haftu.

## Do sprawdzenia na maszynie
- Nowe ściegi (konturowe, gradient, sierść, kratka, satyna napisów) — jeszcze nie szyte.
- Gęstość i kompensacja na koszulce (preset „Koszulka”).

## Znane ograniczenia
- Satyna na literach z rozwidleniami (A, K, X) bywa chaotyczna.
- Zdjęcia z drobnymi detalami dają dużo obcięć nici.
- Maszyna pokazuje kody Madeiry przeliczone z palety Brothera (np. 1747 → 1917); właściwe numery są na karcie haftu.

## Plan
4. Wycinanie: SAM (klik → zaznaczenie AI, model do pobrania).
5. Własne designy: rysowanie (pióro, kształty, tekst z satyną), obiekty wektorowe w projekcie, parametry ściegu na obiekt (gęstość, podkład, kompensacja), projekty bez obrazu.
Później: mniej obcięć przy zdjęciach, kody Madeira w pliku (PES v6), lepsza satyna na rozwidleniach.
