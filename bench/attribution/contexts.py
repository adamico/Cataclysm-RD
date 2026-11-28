"""The file-stem rule: which bounded context of ADR 0002 a BN source file belongs to.

A file goes to exactly one context, its main one, as in docs/estimate.md. Rules are
tried in order and the first match wins; a path is matched relative to BN's `src/`.
Files outside BN (the standard library, vendored code) belong to no context.
"""

import re

CONTEXTS = (
    "Monsters",
    "Characters",
    "NPC society",
    "Combat",
    "Magic",
    "Reality bubble",
    "World generation",
    "Perception",
    "Fields",
    "Weather",
    "Items",
    "Crafting",
    "Vehicles",
    "Turn loop",
    "Scripting",
    "Records",
)
MACHINERY = "Machinery"
FRONTEND = "Frontend"

VENDORED = re.compile(
    r"^(lua|sol|third-party)/|^(fmtlib_.*|wdirent|mingw\.thread|simplexnoise)$"
)

# (context, regex over the path relative to src/ without its extension)
RULES = (
    # Frontend: the rubric's split rule (docs/research/engine-scoring-rubric.md).
    (
        FRONTEND,
        r"(_ui|_display|_win|_menu|menu_.*|^ui_.*|ui_manager)$|^(cata_tiles.*|sdl.*|output|panels.*|"
        r"wincurse|cursesport|cursesdef|ncurses_def|advanced_inv.*|pixel_minimap.*|font_loader|"
        r"mod_tileset|color|color_loader|popup|uistate|display|widget|animation|drawing_primitives|"
        r"editmap|game_inventory|help|descriptions|bodygraph|veh_interact|crafting_gui|iuse_software.*|"
        r"magic_teleporter_list|auto_note|auto_pickup|distraction_manager|overlay_ordering|music|"
        r"string_editor_window|input|action|map_item_stack|item_search|iteminfo_query|live_view|"
        r"ascii_art|game_ui|rotatable_symbols|wish|newcharacter|string_input_popup|ui|"
        r"worldfactory|title_screen|armor_layers|loading_ui|lua_sidebar_widgets|lua_action_menu|"
        r"dynamic_atlas|ime|cata_tiles_color|path_display|zone_draw_options|messages|"
        r"vehicle/veh_interact|vehicle/vehicle_display|character_preview|main_menu|debug_menu|"
        r"examine_item_menu|safemode_ui|scores_ui|diary_ui)$",
    ),
    ("Scripting", r"^(catalua.*|lua_.*)$"),
    (
        "Fields",
        r"^(map/field.*|map/emit|map/map_field|map/submap_fields|fire|fire_spread_loader|"
        r"fungal_effects|field_type)$",
    ),
    (
        "Perception",
        r"^(map/lightmap|map_memory|shadowcasting|compute/.*|shaders/.*|scent_map|scent_block|"
        r"sounds|fragment_cloud|vision|map/vision.*)$",
    ),
    ("Vehicles", r"^(vehicle/.*|tileray|grab)$"),
    ("Magic", r"^(magic/.*|enchantments/.*|relic)$"),
    (
        "World generation",
        r"^(mapgen/.*|overmap(?!_ui).*|omdata|om_direction|regional_settings|start_location|"
        r"cellular_automata|world_type|map_extras)$",
    ),
    ("Weather", r"^(weather/.*)$"),
    (
        "Monsters",
        r"^(monster.*|mtype|monmove|monattack|mattack_.*|mongroup|monstergenerator|mondeath|"
        r"mondefense|monexamine|monfaction|behavior.*|creature_tracker|batch_turns|harvest)$",
    ),
    (
        "NPC society",
        r"^(npc.*|dialogue.*|condition|mission.*|faction|speech|basecamp.*)$",
    ),
    (
        "Combat",
        r"^(melee|ranged.*|ballistics|projectile|dispersion|damage|martialarts|"
        r"character_martial_arts|creature_throw)$",
    ),
    (
        "Crafting",
        r"^(recipe.*|crafting.*|requirements|craft_command|construction.*|salvage)$",
    ),
    (
        "Items",
        r"^(item.*|itype|iuse.*|inventory|visitable|locations|location_.*|detached_ptr|material|"
        r"ammo.*|flag|fault|artifact.*|pickup.*|rot|active_item_cache|drop_token|handle_liquid|"
        r"clothing_.*|gun_mode|reload/.*|iteminfo_.*)$",
    ),
    (
        "Characters",
        r"^(character.*|creature.*|avatar.*|player.*|pldata|mutation.*|bionics|effect|bodypart|"
        r"anatomy|addiction|disease|morale.*|skill.*|profession|scenario|activity_.*|suffer|vitamin|"
        r"regen|bonuses|flag_trait|trait_group|char_validity_check|wisheffect|consumption|stomach)$",
    ),
    (
        "Reality bubble",
        r"^(map/.*|active_tile_data.*|distribution.*|fluid_grid|trap|trapfunc|iexamine.*|gates|"
        r"map_iterator|pathfinding|simple_pathfinding|travel/.*|clzones|dimension_info|teleport|"
        r"computer.*|submap.*|mapdata|map_selector|legacy_pathfinding|explosion.*)$",
    ),
    (
        "Turn loop",
        r"^(game|gamemode.*|action_time_scale|timed_event|handle_action|calendar|game_object)$",
    ),
    (
        "Records",
        r"^(achievement|event.*|stats_tracker|kill_tracker|memorial_logger|diary|scores)$",
    ),
)

COMPILED = tuple((context, re.compile(pattern)) for context, pattern in RULES)


def source_stem(path):
    """The path relative to BN's src/, without its extension, or None outside BN."""
    if path is None:
        return None
    marker = "/src/"
    if path.startswith("/"):
        if marker not in path:
            return None
        path = path[path.rindex(marker) + len(marker) :]
    stem = re.sub(r"\.(cpp|h|hpp|c|inl|hlsl)$", "", path)
    if VENDORED.search(stem):
        return None
    return stem


def context_of(path):
    """The context a BN source file belongs to; Machinery by default, None outside BN."""
    stem = source_stem(path)
    if stem is None:
        return None
    for context, pattern in COMPILED:
        if pattern.search(stem):
            return context
    return MACHINERY
