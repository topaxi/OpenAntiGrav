"""The track model, mirroring `oag_trackfile::Track` field for field.

Every float held here is an exact `f32` value widened to a Python float, so
packing it back with `struct` is bit-exact. Nothing in this module imports
`bpy`, which is what lets the format code run (and be tested) without Blender.
"""

from dataclasses import dataclass, field

SHORT_POINT_VERSION = 0x107
HEADER_WORD = 0xFFFFFFFF

# The six surface tags `oag_trackfile` knows, in the glb's `oag_kind` extra.
COLLISION_KINDS = ("floor", "wall", "reset", "mag_floor", "cage", "track_wall")


@dataclass
class SplinePoint:
    pos: tuple
    tangent: tuple
    down: tuple
    lateral: tuple
    progress: float
    half_width_left: float
    half_width_right: float
    ai_bound_left: float
    ai_bound_right: float
    racing_line: float
    section_id: int
    flags: int
    light_scale: tuple
    # (lane band low, lane band high, speed floor) or None.
    ai_bytes: tuple = None
    # The collision cage's eight signed bytes, or None when the point authors none.
    cage: tuple = None


@dataclass
class Path:
    points: list
    max_spacing: float
    entry: int = None
    exit: int = None
    # A simulation mod's properties (`mod_*` on the spline object, prefix stripped), as
    # a pad's: a mod finds a way round a fork by them (a pit lane's `pit`).
    props: dict = field(default_factory=dict)


@dataclass
class Junction:
    prev: tuple
    next: tuple


@dataclass
class Start:
    position: tuple
    left: tuple
    up: tuple
    forward: tuple


@dataclass
class Pad:
    to_world: tuple  # 16 floats, row-major, row-vector convention
    min: tuple
    max: tuple
    disabled: float = 0.0
    # A simulation mod's properties (`mod_*` on the empty, prefix stripped): name to
    # float, a bool already 1.0 or 0.0. The engine gives none a meaning.
    props: dict = field(default_factory=dict)
    # Its pad set, as `_OAG_PAD_SET` stores it (`padfile.SETS`); 0 is no set.
    set: int = 0


@dataclass
class PadRule:
    """What one race mode says of the pads; None keeps what the host title does."""

    weapon_sets: int = None
    speed: bool = None


@dataclass
class Trigger:
    """A box a simulation mod hears a craft enter and leave (`oag/triggers/<name>`)."""

    name: str
    to_world: tuple  # 16 floats, like a pad's
    min: tuple
    max: tuple
    props: dict = field(default_factory=dict)
    # The channel a craft entering it sends (`oag_emit`), `<id>/<name>`; None sends nothing.
    emits: str = None


@dataclass
class CollisionMesh:
    vertices: list
    triangles: list
    scalars: list


@dataclass
class CollisionNode:
    kind: str
    meshes: list
    name: str = None
    version: int = HEADER_WORD


@dataclass
class Part:
    """How one collision node moves; its vertices are in its own space. Keys are (second, tuple)."""

    node: int
    translation: tuple
    rotation: tuple
    moves: list = field(default_factory=list)
    turns: list = field(default_factory=list)
    carries: bool = True


# The seconds a gate that can be sent back keeps a craft waiting before it opens by itself, and the
# fewest and most a file may set; 0 is never.
GIVES_WAY = 15.0
GIVES_WAY_RANGE = (1.0, 600.0)


@dataclass
class Mover:
    """One animation that moves colliders; the art's half is the `Animation` of the same name."""

    name: str
    parts: list = field(default_factory=list)
    repeat: str = "loop"
    on: str = None
    on_value: float = None
    back: tuple = None


# The titles a track may name as its host (`[track] host`) or offer itself on
# (`[track] titles`), spelled the way `oag_source::layers::slug` spells a title's
# name. The host is the disc the art borrows from (host textures, the sky);
# required exactly when it borrows, and on another title such a track runs as a
# Race Remix with the host as the track source (ADR-0076, decision 13).
HOSTS = ("wipeout-pulse", "wipeout-pure", "wipeout-hd", "wipeout-omega-collection", "wipeout-2048")


# The shortest and longest `air_seconds` the reader takes (`oag_trackfile::AIR_SECONDS`).
AIR_SECONDS = (1.0, 60.0)


@dataclass
class Track:
    id: str
    title: str
    host: str
    titles: list
    point_version: int
    paths: list
    junctions: list
    start: Start
    nodes: list
    speedup_pads: list = field(default_factory=list)
    weapon_pads: list = field(default_factory=list)
    notes: list = field(default_factory=list)
    art: "Art" = None
    # The track's own properties for a simulation mod (`[props]`), and its triggers.
    props: dict = field(default_factory=dict)
    triggers: list = field(default_factory=list)
    # The channels the track publishes (`[channels] publishes`): a trigger's `oag_emit` names one.
    channels: list = field(default_factory=list)
    # Which pads each race mode arms (`[pads.<mode>]`): mode name to `PadRule`.
    pad_rules: dict = field(default_factory=dict)
    # `[track] air_seconds`: seconds in the air before a craft is put back, None for the game's own.
    air_seconds: float = None
    # `[preview] pictures`: the stills a track screen shows, names relative to the manifest.
    previews: list = field(default_factory=list)
    # The collision that moves, and `[track] trapped`: what happens to a craft it leaves no room.
    movers: list = field(default_factory=list)
    trapped: str = "put_back"
    # What the race sends on `channels` by itself (`[[channels.send]]`).
    sends: list = field(default_factory=list)
    # What the scene says that an author should look at; never written.
    warnings: list = field(default_factory=list)


@dataclass
class Send:
    channel: str
    on: str  # "leader_lap", "craft_lap" or "go"
    after: float  # laps completed, or seconds after GO
    every: float = None  # and again every so many; None sends once
    values: list = field(default_factory=list)  # one is picked for each send; empty is 1


# The art section (ADR-0076): what the renderer draws and the simulation never reads.

BLENDS = ("opaque", "cutout", "alpha", "additive", "unblended")
SHADOW_ROLES = ("both", "cast", "receive", "none")


@dataclass
class ArtMesh:
    """One draw: `oag/art/<n>`. Colours are linear RGB plus coverage alpha."""

    name: str
    positions: list
    normals: list
    texcoords: list  # texture v down, as the disc's
    colours: list
    indices: list
    texture: int = None
    blend: str = "opaque"
    culled: bool = True
    lit: bool = False
    shadow: str = "both"
    alpha_ref: int = None
    layer: int = 0
    # Rest pose ((tx, ty, tz), (qx, qy, qz, qw), (sx, sy, sz)) in the format's axes, only on a mesh an
    # animation moves; its vertices are then in the node's own space.
    transform: tuple = None
    pad: str = None  # "speedup" or "weapon": a pad plate, drawn with the host's pad models
    pad_index: int = None  # which pad of that kind the plate shows, its position in the list
    glow: int = None  # 0..=255, what the surface stamps into the bloom's glow mask
    shine: int = None  # a texture drawn over it a second time as an environment map
    water: bool | float = False  # the engine's own water, by texture: True, or units per wave tile
    scroll: tuple = None  # (u, v) texture widths a second the texture slides by
    section: int = None  # the `Section` it stands in; None is always drawn
    shader: str = None  # a key of the mod's [shaders], drawn over the material; oag_shader


PAD_PLATES = ("speedup", "weapon")
REPEATS = ("loop", "clamp")
PATHS = ("translation", "rotation", "scale")


@dataclass
class Channel:
    """One glTF animation channel. `target` is an art mesh index or "sun"; `values` are tuples."""

    target: object
    path: str
    times: list
    values: list
    interpolation: str = "LINEAR"


@dataclass
class Animation:
    name: str
    channels: list = field(default_factory=list)
    repeat: str = "loop"
    # The channel that starts it (`oag_on`); None plays from the clock's zero.
    on: str = None
    # With `on`: only an event carrying exactly this value starts it (`oag_on_value`); None, any.
    on_value: float = None
    # With `on`, and only where it moves collision: what plays it backwards, as (channel, value or
    # None for any, seconds until it gives way) (`oag_off`, `oag_off_value`, `oag_gives_way`).
    back: tuple = None


@dataclass
class Sun:
    direction: tuple  # unit, towards the sun
    colour: tuple  # linear RGB
    intensity: float = 1.0
    angular_diameter: float = 0.0  # degrees
    shadows: bool = True


@dataclass
class DirectionalLight:
    direction: tuple
    colour: tuple
    intensity: float = 1.0


@dataclass
class LensFlare:
    atlas: int = None
    colour: tuple = None
    direction: tuple = None


@dataclass
class Texture:
    """Exactly one of `image` (a file beside the manifest) or `host` (entry, name). `also`: the
    further (entry, name) places a host texture is looked for in."""

    image: str = None
    host: tuple = None
    also: tuple = ()


@dataclass
class Skybox:
    """The track's own sky (ADR-0076 decision 14): a texture row per cube face
    (+X, -X, +Y zenith, -Y nadir, +Z, -Z; None draws the gradient) and/or the
    gradient from `horizon` to `zenith`, linear RGB."""

    faces: tuple = (None,) * 6
    zenith: tuple = None
    horizon: tuple = None


@dataclass
class Section:
    """One row of the visibility table: what may be drawn from inside section `id` beside itself."""

    id: int  # 0..=63
    min: tuple  # the box about its meshes
    max: tuple
    sees: list


@dataclass
class Camera:
    """A place a trackside camera stands and the point of the road it covers."""

    eye: tuple
    aim: tuple


@dataclass
class PlacedEffect:
    """One of the host title's particle effects in the scenery, by name."""

    name: str
    position: tuple
    up: tuple  # unit
    every: float = None  # with `at`: a round's length in seconds; None plays all race long
    at: list = field(default_factory=list)  # (start, length) of each burst in the round
    light: tuple = None  # (colour, inner, outer)


@dataclass
class Art:
    meshes: list = field(default_factory=list)
    textures: list = field(default_factory=list)
    sky: str = None
    skybox: Skybox = None
    sun: Sun = None
    ambient: tuple = None
    lights: list = field(default_factory=list)
    lens_flare: LensFlare = None
    sections: list = field(default_factory=list)  # the visibility table; empty draws everything
    cameras: list = field(default_factory=list)
    screen: str = None  # the name of the art mesh that shows the running race
    start_board: str = None  # the name of the art mesh the start is counted down on
    effects: list = field(default_factory=list)
    animations: list = field(default_factory=list)
    sun_rotation: tuple = None  # the oag/sun node's rest rotation, exactly when the sun turns
    draw_collision: bool = False  # [art] draw_collision: the flat-shaded collision under the art
    # Each own image's PNG bytes by file name, written beside the manifest; not in the format.
    image_files: dict = field(default_factory=dict, compare=False, repr=False)

    def borrows_from_a_disc(self):
        """A host texture or a sky: the track must name its host."""
        return self.sky is not None or any(t.host is not None for t in self.textures)
