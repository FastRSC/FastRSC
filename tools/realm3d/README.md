# Realm cards in 3D

The home page's realm cards and the link previews show a realm's crowd as the 3D map draws it, as plain images the
website makes (`web/…/map/RealmCard3d.java`). The static world is baked here, once per map bake, on a GPU; the website
draws the live players, NPCs and ground items over it in Java2D (`web/…/map/card3d/`), with no browser or GPU of its
own.

## The bake

`bake-realm.sh MAP_BAKE OUT` makes a realm's card bake from its map bake (map-bake's `--out`) into `OUT/<key>`, unless
it is there already, and prints the key. The key covers the map bake's hash, the settings at the top of the script and
`bake.mjs` itself: a deploy whose map data is unchanged makes nothing. A change to the viewer's drawing that the cards
should show bumps its `FORMAT`.

It serves the map bake through this checkout's viewer (`rsc-map-renderer/viewer`, the `__w3dBake` hook) to headless
Chromium on the GPU (`bake.mjs`, which refuses any renderer but NVIDIA's), three angles at once, each in a browser of
its own. `bake.mjs`
says what it writes; `card3d.json` lists it. The website reads the bake from `<bake_dir>/card3d/<key>`, the key in
`<bake_dir>/card3d/current`, which it looks at again once a minute, and draws a realm's cards flat (the 2D map) while it
has none or one made from another map bake. A new map bake takes a few hours of GPU a realm to bake for, so a deploy
ships the card bake apart, after the map, and the cards stay flat until it lands.

A tile of the bake is a colour JPEG and a depth file (`.q`), each about 40 KB for 512 px square: about 1.7 KB an
angle a world tile near land, both levels together.

## The compositor by hand

`CardTool` (`./gradlew :web:cardTool --args="…"`) takes a card bake, its map bake's `api/world3d` and a scene
(`CardScene`: a crowd, a camera, the cards to draw):

- `bench BAKE WORLD3D SCENE [FRAMES [WxH]]`: frames of the scene at each of the bake's angles in turn, each from a cold
  tile cache, as the website draws them; prints each stage's time a frame. To profile it, run it under JFR:
  `./gradlew :web:cardTool -PcardTool.jfr=cards.jfr --args="bench …"` records `web/cards.jfr` (JDK Mission Control,
  or `jfr print --events jdk.ExecutionSample`).
- `frame BAKE WORLD3D SCENE ANGLE WxH OUT.png`: one card, and the 3D map URL's camera that shows the same view, to set
  beside the live map.
- `fixture BAKE WORLD3D SCENE OUT`: the scene's cards as golden images, with the parts of the bake and the atlases they
  read, for `CardGoldenTest`.

## The regression check

`CardGoldenTest` draws the fixture's crowd (`web/src/test/resources/fastrsc/web/map/card3d/fixture/`: real tiles and
real sprites, cut to what its cards read) at several angles, zooms and sizes and fails on any pixel that differs from
its golden image, leaving what it drew in `web/build/card3d-golden/`. A change to the compositor that keeps its output
passes it unchanged; one meant to change the cards remakes the fixture (`fixture … scene.json OUT`) and replaces the
golden images once they have been looked at.
