"""What the legendary themes' Kotlin fed their AGSL programs, and how each becomes a pixshade effect.

Colours are the themes' own (`hexc(0xRRGGBB)`), so each effect looks as it does in the app and ignores `Ctx.pal`.
`u` sets uniforms by their AGSL name with a Rust expression over `c: &Ctx`; slots not named stay zero.
A day cycle of 120 s stands in for the clock the app feeds (`hour`, `daylight`).
"""


def hx(rgb):
    return f"hexc(0x{rgb & 0xFFFFFF:06X})"


def v4(a, b=0.0, c=0.0, d=0.0):
    return f"vec4({a}, {b}, {c}, {d})"


HOUR = "vec4((c.time * 0.2 + 8.0) % 24.0, 0.0, 0.0, 0.0)"   # a day in two minutes, starting in the morning
DAYLIGHT = "vec4(0.5 + 0.5 * sin(c.time * 0.052), 0.0, 0.0, 0.0)"

THEMES = {
    "winter": {
        "title": "Winter: snow in two layers.",
        "bg": 0x06161A,
        "programs": [
            dict(id="winter_snow_back", name="Winter snow", kind="gen", main="winter/winter_back.agsl",
                 desc="Falling flakes with crystal arms and a snowflake in each top corner, behind the interface",
                 u=dict(tint=hx(0xF5F9FF))),
            dict(id="winter_snow_front", name="Winter frost", kind="post", main="winter/winter_front.agsl",
                 desc="Big flakes drifting in front and a frosted rim",
                 u=dict(tint=hx(0xF5F9FF), tint2=hx(0x9FB8D6))),
        ],
    },
    "retroterminal": {
        "title": "Retro terminal: a CRT in front of the picture.",
        "bg": 0x020A04,
        "programs": [
            dict(id="retro_crt_green", mod="p_retroterminal", name="Green CRT", kind="post",
                 main="retroterminal/retroterminal.agsl",
                 desc="Scanlines, phosphor flicker, a rolling refresh bar, static and a curved vignette in phosphor green",
                 u=dict(tint=hx(0x2BFF5E), tint2=hx(0xC4FFCF)),
                 variants=[dict(id="retro_crt_green"),
                           dict(id="retro_crt_amber", name="Amber CRT", desc="The same CRT in amber phosphor",
                                u=dict(tint=hx(0xFFB000), tint2=hx(0xFFE6B0)))]),
        ],
    },
    "noir": {
        "title": "Noir: old film over the picture.",
        "bg": 0x050506,
        "programs": [
            dict(id="noir_film", mod="p_film", name="Noir film", kind="post", main="noir/film.agsl",
                 desc="Jumping fine grain, lamp flicker, scratches, dust and a vignette: white light on the dark look",
                 u=dict(frame="floor(c.time * 12.0) % 4096.0", paper="0.0"),
                 variants=[dict(id="noir_film"),
                           dict(id="noir_film_paper", name="Noir film (paper)",
                                desc="The same film on a light page: it turns to ink", u=dict(paper="1.0"))]),
        ],
    },
}


# ---------------------------------------------------------------- batch 2

def kind_post_or_gen(kind):
    return kind


THEMES["matrix"] = {
    "title": "Matrix: falling code, a glitching screen and a flight through the rain.",
    "bg": 0x000A04,
    "programs": [
        dict(id="matrix_rain_front", name="Matrix rain (front)", kind="post", main="matrix/front_main.agsl",
             desc="Rune rain in front of the interface, bright heads and fading tails",
             u=dict(tint=hx(0x00FF66), tint2=hx(0xB6FFCF))),
        dict(id="matrix_rain_mid", name="Matrix rain (mid)", kind="post", main="matrix/mid_main.agsl",
             desc="The mid layer of falling runes, dimmer and slower than the front",
             u=dict(tint=hx(0x00FF66), tint2=hx(0xB6FFCF))),
        dict(id="matrix_surge", name="Matrix surge", kind="post", main="matrix/surge_main.agsl",
             desc="A wave of code that sweeps the screen now and then",
             u=dict(tint=hx(0x00FF66), tint2=hx(0xB6FFCF))),
        dict(id="matrix_flight", name="Matrix flight", kind="gen", main="matrix/flight.agsl",
             desc="Flying through endless walls of falling code",
             u=dict(tint=hx(0x00FF66), tint2=hx(0xB6FFCF))),
        dict(id="matrix_glitch", name="Matrix glitch", kind="post", main="matrix/glitch.agsl",
             desc="Rows slide sideways and break into code, then settle",
             u=dict(tint=hx(0x00FF66), tint2=hx(0xB6FFCF))),
        dict(id="matrix_screen_glitch", name="Matrix screen glitch", kind="post", main="matrix/screen_glitch.agsl",
             desc="Whatever is on screen is read out as a grid of code, cell by cell",
             u=dict(tint=hx(0x00FF66), tint2=hx(0xB6FFCF))),
    ],
}

THEMES["cyberpunk"] = {
    "title": "Cyberpunk: neon glitches over the picture.",
    "bg": 0x050505,
    "programs": [
        dict(id="cyberpunk_scan", name="Cyberpunk scan", kind="post", main="cyberpunk/cyberpunk.agsl",
             desc="Cyan and magenta scan lines, flicker and a glitch band over everything",
             u=dict(tint=hx(0x00E5FF), tint2=hx(0xFF2E88), intensity="0.4")),
        dict(id="cyberpunk_glitch_title", name="Cyberpunk glitch title", kind="post", main="cyberpunk/glitch_title.agsl",
             desc="Rows tear sideways and ghost in hot red and cool cyan, on a five second beat",
             u=dict(tint=hx(0xFCEE09), tint2=hx(0xFF003C), params=hx(0x00F0FF))),
        dict(id="cyberpunk_component_glitch", name="Cyberpunk component glitch", kind="post",
             main="cyberpunk/cyberpunk_component.agsl",
             desc="Blocks of the interface break up with hot and cool ghosts",
             u=dict(tint=hx(0xFF003C), tint2=hx(0x00F0FF))),
    ],
}

THEMES["synthwave"] = {
    "title": "Synthwave: a neon night, a lens filter and a screen that turns to code.",
    "bg": 0x0B0620,
    "programs": [
        dict(id="synthwave_tape", name="Synthwave tape", kind="post", main="synthwave/synthwave.agsl",
             desc="Tape noise, tracking lines and pink and cyan edges",
             u=dict(tint=hx(0xFF2E93), tint2=hx(0x39E6FF))),
        dict(id="synthwave_scene", name="Synthwave scene", kind="gen", main="synthwave/synth.agsl",
             desc="A slit sun, a neon ridge and a rolling perspective grid",
             u=dict(tint=hx(0xFF2E97), tint2=hx(0x18E4FF), params=hx(0xFFE45C), params2=hx(0xFF9E1F),
                    params3=hx(0xFF2E97))),
        dict(id="synthwave_filter", name="Synthwave lens", kind="post", main="synthwave/filter.agsl",
             desc="A soft pink and cyan vignette, a warm light leak and a faint anamorphic streak",
             u=dict(tint=hx(0xFF2E97), tint2=hx(0x18E4FF), params=hx(0xFF9E1F))),
        dict(id="synthwave_surge", name="Synthwave surge", kind="post", main="synthwave/synthwave_surge_overlay.agsl",
             desc="Code rains down and turns the screen from pink to blue and back",
             u=dict(tint=hx(0x18E4FF), tint2=hx(0xFF2E97), params=hx(0x3D8BFF))),
        dict(id="synthwave_hacker_title", name="Synthwave hacker title", kind="post", main="synthwave/hacker.agsl",
             desc="Letters flicker into code and settle, in blue metal",
             u=dict(tint=hx(0x18E4FF), tint2=hx(0xFF2E97), params=hx(0x3D8BFF))),
        dict(id="synthwave_screen_glitch", name="Synthwave screen glitch", kind="post",
             main="synthwave/synthwave_screen.agsl",
             desc="Slices of the screen turn to code, blue then pink",
             u=dict(tint=hx(0x18E4FF), tint2=hx(0xFF2E97))),
    ],
}

_PETAL = dict(params="vec4(0.0, 0.0, 0.0, 0.0)", params2="vec4(0.0, 0.0, 0.0, 0.0)")
THEMES["expedition"] = {
    "title": "Expedition 33: the Gommage, petals blowing across the screen.",
    "bg": 0x1D1917,
    "programs": [
        dict(id="expedition_petals_back", name="Gommage petals (back)", kind="gen", main="expedition/expedition_back.agsl",
             desc="Crimson, dark and pale petals and streams of them blowing behind the interface",
             u=dict(tint=hx(0xB3262E), tint2=hx(0xF2C6C6), **_PETAL),
             variants=[dict(id="expedition_petals_back"),
                       dict(id="expedition_petals_back_light", name="Gommage petals (back, light)",
                            desc="The same petals on the light look", u=dict(params2="vec4(1.0, 0.0, 0.0, 0.0)"))]),
        dict(id="expedition_petals_front", name="Gommage petals (front)", kind="post", main="expedition/expedition_front.agsl",
             desc="A few big petals and a thin stream drifting in front, with a gust now and then",
             u=dict(tint=hx(0xB3262E), tint2=hx(0xF2C6C6), **_PETAL)),
        dict(id="expedition_gommage", name="Gommage", kind="post", main="expedition/gommage_body.agsl",
             desc="Whatever is on screen crumbles into petals and blows away, then returns",
             u=dict(tint=hx(0xB3262E), tint2=hx(0xF2C6C6), params=hx(0xC9A86A), params2="vec4(0.0, 0.0, 0.0, 0.0)")),
    ],
}

THEMES["lunar"] = {
    "title": "Lunar New Year: blossom petals in lucky red.",
    "bg": 0x2A0F14,
    "programs": [
        dict(id="lunar_petals_back", name="Blossom petals (back)", kind="gen", main="lunar/lunar_back.agsl",
             desc="Red and blossom-white petals drifting behind the interface",
             u=dict(tint=hx(0xC8102E), tint2=hx(0xFFF1E0), **_PETAL)),
        dict(id="lunar_petals_front", name="Blossom petals (front)", kind="post", main="lunar/lunar_front.agsl",
             desc="Big petals and a ribbon of them in front, with a gust now and then",
             u=dict(tint=hx(0xC8102E), tint2=hx(0xFFF1E0), **_PETAL)),
        dict(id="lunar_gommage", name="Lunar petal burn", kind="post", main="lunar/lunar_gommage.agsl",
             desc="The screen turns to petals and gold, and blows away",
             u=dict(tint=hx(0xC8102E), tint2=hx(0xFFF1E0), params=hx(0xF5C242), params2="vec4(0.0, 0.0, 0.0, 0.0)")),
    ],
}

THEMES["celestial"] = {
    "title": "Celestial: a volumetric sky of clouds and light.",
    "bg": 0x0A0F24,
    "programs": [
        dict(id="celestial_sky", name="Celestial sky", kind="gen", main="celestial/celestial_main.agsl",
             desc="A raymarched volume of cloud and light that goes from day to night",
             u=dict(params=DAYLIGHT)),
        dict(id="celestial_clouds", name="Celestial clouds", kind="post", main="celestial/celestial_overlay.agsl",
             desc="Clouds drifting over the picture, lit by the hour", u=dict(params=DAYLIGHT)),
    ],
}

THEMES["dune"] = {
    "title": "Dune: a desert with two suns and a sandstorm.",
    "bg": 0x1A0E08,
    "programs": [
        dict(id="dune_desert", name="Dune desert", kind="gen", main="dune/dune_back.agsl",
             desc="Dunes, haze and the suns and moons of the hour", u=dict(params=HOUR)),
        dict(id="dune_sand", name="Dune sand", kind="post", main="dune/dune_front.agsl",
             desc="Gusts of sand streaming across the picture", u=dict(params=HOUR)),
        dict(id="dune_storm", name="Dune sandstorm", kind="post", main="dune/dune_storm_content.agsl",
             desc="The picture shears and fills with sand in a storm that comes and goes",
             u=dict(tint=hx(0xE8B070), tint2=hx(0xFFE6B8))),
    ],
}

_MOE = {
    "day": dict(ink=0x1E2A3A, uiInk=0x1E2A3A, accent=0xE0643A, bg=0xF7E2A4,
                cols=[0x2C4EAE, 0xF7E2A4, 0xF5D36A, 0xE0A24E, 0xD88A7A, 0xB9A2CC, 0xF0D49A, 0x6FAE7C, 0xFCF3DD, 0x5B5A9A, 0xAFCDEB, 0xA9C9EA],
                moon=0.0),
    "night": dict(ink=0x0A0C26, uiInk=0xFFF1D6, accent=0xFF7A4A, bg=0x2B2E78,
                  cols=[0x070A24, 0xD9724E, 0xF2A25C, 0x8A5A8E, 0x6B4A86, 0x4B4A93, 0x3A3068, 0x3E8F8A, 0x8F9BD4, 0x0E1030, 0x2B2E78, 0x8D9BD3],
                  moon=1.0),
}


def moebius_params(look, cloud=0.3, rain=0.0, snow=0.0, wind=0.3, storm=0.0):
    m = _MOE[look]
    names = ["params"] + [f"params{i}" for i in range(2, 13)]
    u = {}
    for i, (n, c) in enumerate(zip(names, m["cols"])):
        a = m["moon"] if i == 11 else 1.0
        u[n] = f"vec4(hexc(0x{c:06X}).x, hexc(0x{c:06X}).y, hexc(0x{c:06X}).z, {a})"
    u["params13"] = f"vec4({cloud}, 0.0, {rain}, {snow})"
    u["params14"] = f"vec4({storm}, 0.0, 0.0, {wind})"
    u["tint"] = hx(m["ink"])
    u["tint2"] = hx(m["accent"])
    return u


THEMES["moebius"] = {
    "title": "Moebius: the hand-drawn deserts of Jean Giraud.",
    "bg": 0xF7E2A4,
    "programs": [
        dict(id="moebius_desert", mod="p_moebius_back", name="Moebius desert", kind="gen", main="moebius/moebius_back.agsl",
             desc="Flat colour, thin ink lines, pen hatching and stipple: mesas, spires, a flock and a huge moon",
             u=moebius_params("day"),
             variants=[dict(id="moebius_desert"),
                       dict(id="moebius_desert_night", name="Moebius desert (night)",
                            desc="The same desert under a glowing moon and stars", u=moebius_params("night")),
                       dict(id="moebius_desert_storm", name="Moebius desert (storm)",
                            desc="The same desert under a storm: dark cloud, rain and lightning",
                            u=moebius_params("day", cloud=1.0, rain=0.8, wind=0.8, storm=1.0))]),
        dict(id="moebius_paper", name="Moebius paper", kind="post", main="moebius/moebius_front.agsl",
             desc="The grain of the paper and a few seeds drifting up, all in ink",
             u=dict(tint=hx(0x1E2A3A), tint2=hx(0xE0643A))),
        dict(id="moebius_rain", name="Moebius rain", kind="post", main="moebius/moebius_weather.agsl",
             desc="Pen-drawn rain streaks over the picture",
             u=dict(tint=hx(0x1E2A3A), params13="vec4(0.0, 0.0, 1.0, 0.0)", params14="vec4(0.0, 0.0, 0.0, 0.4)"),
             variants=[dict(id="moebius_rain"),
                       dict(id="moebius_snow", name="Moebius snow", desc="Pen-drawn snow drifting over the picture",
                            u=dict(params13="vec4(0.0, 0.0, 0.0, 1.0)"))]),
    ],
}


# ---------------------------------------------------------------- batch 3

def weather(cloud=0.25, dark=0.0, rain=0.0, snow=0.0, storm=0.0, fog=0.0, sun=1.0, wind=0.3, daylight=1.0):
    """The weather slots the apps write to params3..params5 (LegendaryWeather.writeWeather)."""
    return dict(params3=f"vec4({cloud}, {dark}, {rain}, {snow})", params4=f"vec4({storm}, {fog}, {sun}, {wind})",
                params5=f"vec4({daylight}, 0.0, 0.0, 0.0)")


def v(rgb, a="1.0"):
    return f"vec4(hex3(0x{rgb:06X}).x, hex3(0x{rgb:06X}).y, hex3(0x{rgb:06X}).z, {a})"


_GH = {
    "valley": dict(jungle=0, night=0, ink=0x1F3B55, uiInk=0x1F3B55, accent=0x2E73B5, bg=0xDDEFF2,
                   cols=[0x5FA3D8, 0xDDEFF2, 0x9CB9C9, 0x7FB06A, 0x5E9A4F, 0xFBFAF2, 0x5B7FA6, 0xD9A05B],
                   roof=0xB5532F, stone=0xD8C39A, sun=0xFFF0B0, moon=0xE8EEFF),
    "jungle": dict(jungle=1, night=0, ink=0x07141B, uiInk=0xE6F4EA, accent=0x5ED3FF, bg=0x1B3F57,
                   cols=[0x0B1A33, 0x1C4B63, 0x25506A, 0x1B3F57, 0x10303F, 0xBFE3DC, 0x08141F, 0xC98FB0],
                   roof=0xB04A6A, stone=0x2FD3B5, sun=0xFFF0B0, moon=0xE8EEFF),
    "night": dict(jungle=0, night=1, ink=0x0B1230, uiInk=0xEAF0FF, accent=0xF2C46A, bg=0x0A1030,
                  cols=[0x0A1030, 0x3A4C7A, 0x3A4F70, 0x2F4F46, 0x23403A, 0xA9B8DA, 0x0E1830, 0xE0B070],
                  roof=0x8A4A3A, stone=0x8A8AA0, sun=0xFFF0B0, moon=0xE8EEFF),
}


def ghibli_params(look, **w):
    g = _GH[look]
    names = ["params"] + [f"params{i}" for i in range(2, 9)]
    u = {n: v(c) for n, c in zip(names, g["cols"])}
    u["params9"] = f"vec4({float(g['jungle'])}, 0.0, 0.0, 0.0)"
    u["params10"] = v(g["roof"])
    u["params11"] = v(g["stone"])
    u["params12"] = v(g["moon"], float(g["night"]))
    wt = weather(**w)
    cover = w.get("cloud", 0.25)
    u["params13"] = f"vec4({cover}, {w.get('dark', 0.0)}, {w.get('rain', 0.0)}, {w.get('snow', 0.0)})"
    u["params14"] = f"vec4({w.get('storm', 0.0)}, {w.get('fog', 0.0)}, {1.0 - w.get('sun', 1.0)}, {w.get('wind', 0.3)})"
    u["params15"] = v(g["sun"])
    u["tint"] = hx(g["ink"])
    u["tint2"] = hx(g["accent"])
    return u


THEMES["ghibli"] = {
    "title": "Ghibli: the Valley of the Wind by day and night, and the Toxic Jungle.",
    "bg": 0xDDEFF2,
    "programs": [
        dict(id="ghibli_valley", mod="p_ghibli_back", name="Valley of the Wind", kind="gen",
             main="ghibli/ghibli_back.agsl",
             desc="Pen and ink: windmills on green hills, thatched cottages, drifting clouds and a glider",
             u=ghibli_params("valley"),
             variants=[dict(id="ghibli_valley"),
                       dict(id="ghibli_valley_night", name="Valley of the Wind (night)",
                            desc="The valley under the moon, with glowing windows", u=ghibli_params("night", daylight=0.0)),
                       dict(id="ghibli_jungle", name="Toxic Jungle",
                            desc="Towers of giant fungus in fog, glowing mushrooms and an Ohmu with blue eyes",
                            u=ghibli_params("jungle", daylight=0.0, fog=0.3)),
                       dict(id="ghibli_valley_rain", name="Valley of the Wind (rain)",
                            desc="The valley under a rain cloud", u=ghibli_params("valley", cloud=0.9, dark=0.3, rain=0.8))]),
        dict(id="ghibli_paper", mod="p_ghibli_front", name="Ghibli paper", kind="post", main="ghibli/ghibli_front.agsl",
             desc="The grain of the paper and seeds on the wind, or glowing spores in the jungle",
             u={**ghibli_params("valley"), "tint": hx(0x1F3B55)},
             variants=[dict(id="ghibli_paper"),
                       dict(id="ghibli_spores", name="Ghibli spores", desc="Glowing spores of the Toxic Jungle",
                            u={**ghibli_params("jungle", daylight=0.0), "tint": hx(0xE6F4EA)})]),
    ],
}

_BR_PRIMARY, _BR_ACCENT, _BR_HOT = 0xFFA43A, 0x2FD6D0, 0xFF003C
THEMES["bladerunner"] = {
    "title": "Blade Runner: a rainy 3D night city, a holographic HUD and a screen that shears.",
    "bg": 0x050A0B,
    "programs": [
        dict(id="blade_city", mod="p_blade_city", name="Blade Runner city", kind="gen", main="bladerunner/blade_city.agsl",
             desc="A rainy night city of towers and traffic lights, raymarched, with flying spinners",
             u=dict(tint=hx(_BR_PRIMARY), tint2=hx(_BR_HOT), params=v(_BR_ACCENT), **weather(cloud=0.5, dark=0.3, rain=0.5, daylight=0.0)),
             variants=[dict(id="blade_city"),
                       dict(id="blade_city_clear", name="Blade Runner city (clear)",
                            desc="The same city on a dry night", u=weather(cloud=0.2, daylight=0.0))]),
        dict(id="blade_hud", name="Blade Runner HUD", kind="post", main="bladerunner/blade_overlay.agsl",
             desc="A holographic HUD grid, a rolling line, phosphor tint, mains flicker and glitch slices",
             u=dict(tint=hx(_BR_ACCENT), tint2=hx(_BR_HOT), intensity="0.8")),
        dict(id="blade_title", name="Blade Runner title", kind="post", main="bladerunner/blade_title.agsl",
             desc="The letters shear and jitter in strips, then settle in warm light",
             u=dict(tint=hx(_BR_PRIMARY), tint2=hx(_BR_HOT), params=hx(_BR_ACCENT))),
        dict(id="blade_screen", name="Blade Runner screen glitch", kind="post", main="bladerunner/blade_screen.agsl",
             desc="Strips of the screen shear sideways with hot and cool ghosts",
             u=dict(tint2=hx(_BR_HOT), params=hx(_BR_ACCENT))),
    ],
}


# ---------------------------------------------------------------- batch 4

# Tiles the apps take from the layout: six cards in two columns, in pixels.
_TILES = """    let (w, h) = (c.w as f32, c.h as f32);
    let mut tiles = [Vec4::splat(0.0); 12];
    let mut t = 0;
    while t < 6 {
        let (col, row) = ((t % 2) as f32, (t / 2) as f32);
        tiles[t] = vec4(w * (0.05 + 0.47 * col), h * (0.07 + 0.31 * row), w * 0.43, h * 0.27);
        t += 1;
    }"""

THEMES["turbotransform"] = {
    "title": "Turbo Transform: a red car that changes into a robot, in a metal city of blue light.",
    "bg": 0x05070D,
    "programs": [
        dict(id="turbo_city", mod="p_turbo_city_main", name="Turbo city", kind="gen",
             main="turbotransform/turbo_city_main.agsl",
             desc="A metal city at night: towers in three layers, skyways with traffic, searchlights and hexagon plating, "
                  "with a red car that changes into a robot every thirty seconds",
             u=dict(tint=hx(0xD90F1A), tint2=hx(0x2E9BFF), params=hx(0xCCD4E0))),
        dict(id="turbo_screen", name="Turbo screen change", kind="post", main="turbotransform/turbo_screen_main.agsl",
             desc="Cards break into plates that turn and slide about, seams lit and electricity arcing, every eight seconds",
             pre=_TILES,
             u=dict(tint=hx(0xD90F1A), tint2=hx(0x2E9BFF), rects="tiles",
                    params="vec4(c.time % 8.0, 6.0, c.h as f32 * 0.07, 0.0)")),
    ],
}

THEMES["missions"] = {
    "title": "Mission S: signal red, black and white, with a laser line for every letter.",
    "bg": 0x0B0708,
    "programs": [
        dict(id="mission_screen", name="Mission S screen burn", kind="post", main="missions/mission_screen.agsl",
             desc="Cards are burned away by a running light, tile by tile, and drawn again in lines",
             pre=_TILES,
             u=dict(tint=hx(0xD0202E), tint2=hx(0xD0202E), params=hx(0xF1BCC0), rects="tiles",
                    params3="vec4(c.time % 26.0, 6.0, 14.0, 0.0)")),
        dict(id="mission_title", name="Mission S title", kind="post", main="missions/mission_title.agsl",
             desc="Each letter is drawn by its own laser line, catches a gloss, stays a while and burns away",
             u=dict(tint=hx(0xF4F2F2), tint2=hx(0xD0202E), params=hx(0xEA9BA1))),
    ],
}

THEMES["jedi"] = {
    "title": "Jedi: a battle above a planet, a hologram on the glass.",
    "bg": 0x060A11,
    "programs": [
        dict(id="jedi_front_red", mod="p_jedi_front", name="Jedi scan (Empire)", kind="post", main="jedi/jedi_front.agsl",
             desc="A thin holo scan band and a few ships flying in front of the interface, in red kyber",
             u=dict(tint=hx(0xFF4D4D), tint2=hx(0x6FD2FF), params="vec4(0.0, 0.0, 0.0, 0.0)"),
             variants=[dict(id="jedi_front_red"),
                       dict(id="jedi_front_green", name="Jedi scan (Resistance)",
                            desc="The same, in green kyber with the Resistance ships",
                            u=dict(tint=hx(0x4DFF6A), params="vec4(0.0, 1.0, 0.0, 0.0)"))]),
        dict(id="jedi_title", mod="p_jedi_title_2", name="Jedi hologram title", kind="post", main="jedi/jedi_title_2.agsl",
             desc="Letters flicker in as a hologram, then turn to gold",
             u=dict(tint=hx(0x6FD2FF), tint2=hx(0xFFE81F))),
        dict(id="jedi_hologram", mod="p_jedi_projection_2", name="Jedi hologram", kind="post",
             main="jedi/jedi_projection_2.agsl",
             desc="The picture is projected as a scan-lined blue hologram", u=dict(tint=hx(0x6FD2FF))),
    ],
}


# ---------------------------------------------------------------- batch 5: textures baked inline

def _sky_pre():
    out = ["    let aspect = c.w as f32 / c.h as f32;", "    let tpu = 0.85 * c.h as f32;",
           "    let sky_h = floor(0.62 * tpu + 0.5);"]
    for k, sc in enumerate((4.0, 6.6, 9.2)):
        out += [f"    let ideal{k} = tpu / {sc};",
                f"    let towers{k} = floor(3.0 * aspect * {sc} + 0.5).clamp(4.0, (4096.0 / ideal{k}).max(4.0));",
                f"    let tpt{k} = floor(towers{k} * ideal{k} + 0.5) / towers{k};"]
    return "\n".join(out)


def _sky_bake(k):
    return dict(mod="p_skyline_bake", set=dict(
        resolution=f"vec2(self.skyA.{'xyz'[k]} * self.skyB.{'xyz'[k]}, self.skyB.w)", time="0.0",
        tint="self.tint", tint2="self.tint2", params="self.params",
        bake=f"vec4(self.skyA.{'xyz'[k]}, self.skyB.{'xyz'[k]}, self.skyA.w, {float(k)})"))


THEMES["cyberpunk"]["programs"] += [
    dict(id="p_skyline_bake", mod="p_skyline_bake", name="", desc="", kind="lib", main="cyberpunk/skyline_bake.agsl",
         extra="const float STREET = 0.44;\n"),
    dict(id="cyberpunk_night_city", mod="p_cyberpunk_backdrop", name="Night City", kind="gen",
         main="cyberpunk/cyberpunk_backdrop.agsl",
         desc="A skyline of towers in three layers with blinking aircraft lights, a moon, comets and flyers",
         extra="const float STREET = 0.44;\n", pre=_sky_pre(), bake={f"sky{k}": _sky_bake(k) for k in range(3)},
         u=dict(tint=hx(0xFCEE09), tint2=hx(0xFF003C), params=hx(0x00F0FF),
                skyA="vec4(towers0, towers1, towers2, tpu)", skyB="vec4(tpt0, tpt1, tpt2, sky_h)",
                **weather(cloud=0.2, daylight=0.0)),
         variants=[dict(id="cyberpunk_night_city"),
                   dict(id="cyberpunk_night_city_cyan", name="Night City (cyan)",
                        desc="The same city in cyan with a yellow accent",
                        u=dict(tint=hx(0x00F0FF), params=hx(0xFCEE09))),
                   dict(id="cyberpunk_night_city_rain", name="Night City (rain)",
                        desc="The same city under rain and low cloud",
                        u=weather(cloud=0.9, dark=0.4, rain=0.8, daylight=0.0))]),
]


# ---------------------------------------------------------------- batch 6: pixel worlds without the interactive state

_PIXEL = dict(params2="vec4((c.h as f32 / 90.0).max(1.0), 0.0, 0.0, 0.0)", params="vec4(0.0, 0.0, 0.0, c.h as f32 * 0.12)")

THEMES["supermario"] = {
    "title": "Super Mario: a pixel-art overworld that runs by itself.",
    "bg": 0x5C94FC,
    "programs": [
        dict(id="mario_pixel_sky", mod="p_pixel_back", name="Pixel sky", kind="gen", main="supermario/pixel.agsl",
             define={"LAYER_VALUE": "0.0"},
             desc="A pixel-art sky: stars at night, a sun by day, blocky clouds and the weather",
             u=dict(tint=hx(0xFFF3B0), tint2=hx(0xFFC72C), **_PIXEL, **weather(daylight=1.0)),
             variants=[dict(id="mario_pixel_sky"),
                       dict(id="mario_pixel_sky_night", name="Pixel sky (night)", desc="The same sky at night, with stars",
                            u=weather(daylight=0.0)),
                       dict(id="mario_pixel_sky_rain", name="Pixel sky (rain)", desc="The same sky under rain",
                            u=weather(cloud=0.9, dark=0.4, rain=0.8))]),
        dict(id="mario_pixel_clouds", mod="p_pixel_mid", name="Pixel clouds", kind="post", main="supermario/pixel.agsl",
             define={"LAYER_VALUE": "1.0"}, desc="Blocky clouds and the weather drifting in front of a scene",
             u=dict(tint=hx(0xFFF3B0), tint2=hx(0xFFC72C), **_PIXEL, **weather(cloud=0.6, daylight=1.0))),
        dict(id="mario_runner", mod="p_pixel_front", name="Mario runner", kind="post", main="supermario/pixel.agsl",
             define={"LAYER_VALUE": "2.0"}, desc="Mario runs along the ground in front of the picture, in pixels",
             u=dict(tint=hx(0xFFF3B0), tint2=hx(0xFFC72C), **{**_PIXEL,
                    "params": "vec4((c.time * 0.12 % 1.2 - 0.1) * c.w as f32, 0.0, c.time * 8.0, c.h as f32 * 0.12)"},
                    params11="vec4(0.0, 1.0, 0.0, 0.0)", params14="vec4(0.0, 0.0, 0.0, 1.0)",
                    **weather(daylight=1.0))),
    ],
}

THEMES["minecraft"] = {
    "title": "Minecraft: a blocky overworld.",
    "bg": 0x5C94FC,
    "programs": [
        dict(id="mc_sky", mod="p_minecraft_back", name="Blocky sky", kind="gen", main="minecraft/minecraft.agsl",
             define={"LAYER_VALUE": "0.0"},
             desc="A blocky sky: square sun and moon, stars and square clouds, with the weather",
             u=dict(tint=hx(0xFFFFFF), tint2=hx(0xFFFFFF), **_PIXEL, **weather(daylight=1.0)),
             variants=[dict(id="mc_sky"),
                       dict(id="mc_sky_night", name="Blocky sky (night)", desc="The same sky at night",
                            u=weather(daylight=0.0)),
                       dict(id="mc_sky_rain", name="Blocky sky (rain)", desc="The same sky under rain",
                            u=weather(cloud=0.9, dark=0.4, rain=0.8))]),
        dict(id="mc_clouds", mod="p_minecraft_sky", name="Blocky clouds", kind="post", main="minecraft/minecraft.agsl",
             define={"LAYER_VALUE": "1.0"}, desc="Square clouds and the weather over a picture",
             u=dict(tint=hx(0xFFFFFF), tint2=hx(0xFFFFFF), **_PIXEL, **weather(cloud=0.6, daylight=1.0))),
        dict(id="mc_ground", mod="p_minecraft_scene", name="Blocky ground", kind="post", main="minecraft/minecraft.agsl",
             define={"LAYER_VALUE": "2.0"}, desc="Grass and dirt blocks along the bottom of the picture",
             u=dict(tint=hx(0xFFFFFF), tint2=hx(0xFFFFFF), **_PIXEL, **weather(daylight=1.0))),
    ],
}


THEMES["missions"]["programs"].append(
    dict(id="mission_s_lines", mod="p_mission_s", name="Mission S lines", kind="gen", main="missions/mission_s.agsl",
         desc="Silky red lines flow along the roof, belt and sill of the car, unite into the profile of a racing circuit, "
              "rise to its plan with a light racing round it and flow away again",
         pre="    let m = super::th_missions_sample::sample(c.time);",
         u=dict(params="vec4(1.0, 0.0, 0.0, 0.0)", pts="m.pts", ext="m.ext", st="m.st", sd="m.sd", rv="m.rv"),
         variants=[dict(id="mission_s_lines"),
                   dict(id="mission_s_lines_light", name="Mission S lines (light)", desc="The same lines on the light look",
                        u=dict(params="vec4(0.0, 0.0, 0.0, 0.0)"))]))


# ---------------------------------------------------------------- groups (how pixshade's gallery browses them)

GROUPS = {
    # sources
    "cyberpunk_night_city": "Cities & streets", "cyberpunk_night_city_cyan": "Cities & streets",
    "cyberpunk_night_city_rain": "Cities & streets", "blade_city": "Cities & streets", "blade_city_clear": "Cities & streets",
    "turbo_city": "Cities & streets", "matrix_flight": "Neon & HUDs", "synthwave_scene": "Neon & HUDs",
    "mission_s_lines": "Waves & flow", "mission_s_lines_light": "Waves & flow",
    "mario_pixel_sky": "Game & pixel scenes", "mario_pixel_sky_night": "Game & pixel scenes",
    "mario_pixel_sky_rain": "Game & pixel scenes", "mc_sky": "Game & pixel scenes", "mc_sky_night": "Game & pixel scenes",
    "mc_sky_rain": "Game & pixel scenes",
    # effects
    "retro_crt_green": "CRT & screens", "retro_crt_amber": "CRT & screens", "noir_film": "CRT & screens",
    "noir_film_paper": "CRT & screens", "synthwave_tape": "CRT & screens", "synthwave_filter": "CRT & screens",
    "blade_hud": "CRT & screens", "cyberpunk_scan": "CRT & screens", "jedi_hologram": "CRT & screens",
    "matrix_glitch": "Glitch & distortion", "matrix_screen_glitch": "Glitch & distortion",
    "cyberpunk_glitch_title": "Glitch & distortion", "cyberpunk_component_glitch": "Glitch & distortion",
    "synthwave_hacker_title": "Glitch & distortion", "synthwave_screen_glitch": "Glitch & distortion",
    "blade_title": "Glitch & distortion", "blade_screen": "Glitch & distortion", "jedi_title": "Glitch & distortion",
    "mission_screen": "Glitch & distortion", "mission_title": "Glitch & distortion", "turbo_screen": "Glitch & distortion",
    "expedition_gommage": "Glitch & distortion", "lunar_gommage": "Glitch & distortion",
    "dune_storm": "Glitch & distortion", "synthwave_surge": "Glitch & distortion", "matrix_surge": "Glitch & distortion",
}


def group_of(pid, kind):
    return GROUPS.get(pid) or ("Landscapes & weather" if kind == "gen" else "Overlays & particles")
