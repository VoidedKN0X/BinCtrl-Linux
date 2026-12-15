#!/usr/bin/env python3
"""Builds data/places-be.tsv, the bundled list of Belgian postcodes and place names that lets BinCtrl
find a postcode by a town's name (the Recycle! API only searches by number).

  python3 -I scripts/make-places.py BE.txt data/places-be.tsv

BE.txt comes from https://download.geonames.org/export/zip/BE.zip (GeoNames, CC BY 4.0,
https://www.geonames.org/). GeoNames has one name per place; ALIASES adds the other languages' names
of the larger towns (Luik and Lüttich for Liège, Ronse for Renaix, …). Output: one line per postcode,
"code<TAB>name|name|…", names sorted, the same file in BinCtrl for Linux and for Android.
"""
import sys

ALIASES = {
    "1000": ["Brussel", "Brüssel", "Brussels"],
    "2000": ["Anvers", "Antwerp"],
    "1300": ["Waver"],
    "1370": ["Geldenaken"],
    "1400": ["Nijvel"],
    "1500": ["Hal"],
    "1800": ["Vilvorde"],
    "2800": ["Malines"],
    "3000": ["Louvain", "Löwen"],
    "3700": ["Tongres"],
    "3800": ["Saint-Trond"],
    "4000": ["Luik", "Lüttich"],
    "4280": ["Hannuit"],
    "4300": ["Borgworm"],
    "4500": ["Hoei"],
    "4600": ["Wezet"],
    "5000": ["Namen"],
    "6700": ["Aarlen"],
    "7000": ["Bergen"],
    "7500": ["Doornik"],
    "7700": ["Moeskroen"],
    "7800": ["Aat"],
    "7850": ["Edingen"],
    "8000": ["Bruges", "Brügge"],
    "8400": ["Ostende", "Ostend"],
    "8500": ["Courtrai"],
    "8600": ["Dixmude"],
    "8800": ["Roulers"],
    "8900": ["Ypres"],
    "9000": ["Gand", "Ghent"],
    "9100": ["Saint-Nicolas"],
    "9300": ["Alost"],
    "9600": ["Ronse"],
    "9700": ["Audenarde"],
}

def main(src, dst):
    places = {}
    with open(src, encoding="utf-8") as f:
        for line in f:
            p = line.rstrip("\n").split("\t")
            if len(p) < 3 or p[0] != "BE" or not (p[1].isdigit() and len(p[1]) == 4):
                continue
            name = p[2].strip()
            if name and "|" not in name and "\t" not in name:
                places.setdefault(p[1], set()).add(name)
    for code, extra in ALIASES.items():
        assert code in places, code
        places[code].update(extra)
    with open(dst, "w", encoding="utf-8") as o:
        o.write("# Belgian postcodes and place names, from GeoNames (https://www.geonames.org/, CC BY 4.0),\n")
        o.write("# with other-language names of larger towns added. Made by scripts/make-places.py.\n")
        for code in sorted(places):
            o.write(code + "\t" + "|".join(sorted(places[code])) + "\n")

if __name__ == "__main__":
    main(sys.argv[1], sys.argv[2])
