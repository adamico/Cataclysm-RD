use monsters::ports::Neighbours;
use monsters_characters_stub::StubCharacters;
use monsters_combat_stub::StubCombat;
use monsters_fields_stub::StubFields;
use monsters_items_stub::StubItems;
use monsters_npc_society_stub::StubNpcSociety;
use monsters_perception_stub::StubPerception;
use monsters_reality_bubble_stub::StubRealityBubble;
use monsters_scripting_stub::StubScripting;
use monsters_specials_stub::StubSpecials;
use monsters_vehicles_stub::StubVehicles;
use monsters_world_generation_stub::StubWorldGeneration;

/// One stub per Port of Monsters, each with what it recorded.
#[derive(Clone, Debug, Default)]
pub struct StubbedNeighbours {
    /// The Reality bubble.
    pub reality_bubble: StubRealityBubble,
    /// Vehicles.
    pub vehicles: StubVehicles,
    /// Characters.
    pub characters: StubCharacters,
    /// Items.
    pub items: StubItems,
    /// Perception.
    pub perception: StubPerception,
    /// Combat.
    pub combat: StubCombat,
    /// NPC society.
    pub npc_society: StubNpcSociety,
    /// Fields.
    pub fields: StubFields,
    /// Scripting.
    pub scripting: StubScripting,
    /// The hand-written specials.
    pub specials: StubSpecials,
    /// World generation, for moving the Hordes.
    pub world_generation: StubWorldGeneration,
}

impl StubbedNeighbours {
    /// Lends the stubs to one call of Monsters.
    pub fn neighbours(&mut self) -> Neighbours<'_> {
        Neighbours {
            reality_bubble: &mut self.reality_bubble,
            vehicles: &mut self.vehicles,
            characters: &self.characters,
            items: &mut self.items,
            perception: &self.perception,
            combat: &mut self.combat,
            npc_society: &mut self.npc_society,
            fields: &mut self.fields,
            scripting: &mut self.scripting,
            specials: &mut self.specials,
        }
    }
}
