import unittest

from contexts import context_of


class FileStemRule(unittest.TestCase):
    def assert_context(self, path, context):
        self.assertEqual(context_of(path), context, path)

    def test_each_context_has_a_home_file(self):
        examples = {
            "map/map_field.cpp": "Fields",
            "monmove.cpp": "Monsters",
            "character.cpp": "Characters",
            "npcmove.cpp": "NPC society",
            "melee.cpp": "Combat",
            "magic/magic.cpp": "Magic",
            "map/map.cpp": "Reality bubble",
            "mapgen/mapgen.cpp": "World generation",
            "map/lightmap.cpp": "Perception",
            "weather/weather.cpp": "Weather",
            "item.cpp": "Items",
            "recipe.cpp": "Crafting",
            "vehicle/vehicle.cpp": "Vehicles",
            "game.cpp": "Turn loop",
            "catalua_bindings_map.cpp": "Scripting",
            "achievement.cpp": "Records",
        }
        for path, context in examples.items():
            self.assert_context(path, context)

    def test_header_goes_with_its_stem(self):
        self.assert_context("monster.h", "Monsters")
        self.assert_context("map/field.h", "Fields")

    def test_paths_are_relative_to_bn_src(self):
        self.assert_context("/home/x/bn/src/map/map_field.cpp", "Fields")
        self.assert_context("/home/x/bn/src/item.h", "Items")

    def test_infrastructure_is_machinery(self):
        self.assert_context("json.cpp", "Machinery")
        self.assert_context("rng.h", "Machinery")
        self.assert_context("coordinates.h", "Machinery")

    def test_drawing_is_frontend(self):
        self.assert_context("output.cpp", "Frontend")
        self.assert_context("cata_tiles.cpp", "Frontend")

    def test_code_outside_bn_has_no_context(self):
        self.assert_context("/usr/include/c++/16/bits/stl_vector.h", None)
        self.assert_context("/home/x/bn/src/lua/lvm.c", None)
        self.assert_context("/home/x/bn/src/third-party/flatbuffers/x.h", None)
        self.assert_context("/home/x/bn/src/fmtlib_format.cpp", None)
        self.assert_context(None, None)

    def test_file_stem_beats_directory_for_fields_inside_map(self):
        self.assert_context("map/submap_fields.h", "Fields")
        self.assert_context("map_memory.h", "Perception")
        self.assert_context("map/submap.cpp", "Reality bubble")


if __name__ == "__main__":
    unittest.main()
