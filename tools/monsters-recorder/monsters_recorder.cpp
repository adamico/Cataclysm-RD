// Monsters recorder (Stage 2, issue #36): the C++ oracle for Monsters.
//
// Built from untouched BN sources (Baseline e7b4976) the way the Fields
// recorder is: it links every BN object except rng.cpp.o and main.cpp.o, plus
// the Fields recorder's rng_recording.cpp (the recording copy of BN's
// rng.cpp) and this file. It loads the core Content headlessly, lays a case
// out in the main map (g->m) around the player, and runs, turn by turn, the
// monster parts of BN's own game::do_turn: the daily step, the Horde moves
// every 2.5 minutes with spawning into the bubble, the map caches, the
// turn's sounds, and game::monmove. Single-threaded, level of detail off
// (ADR 0007, "Reference build settings").
//
//   monsters_recorder run --bn <bn-src-dir> --user-dir <scratch> --layout <file>
//                         --seeds 1,2 --turns N --out-dir <dir> [--record] [--case <name>]
//
// Per seed: <out-dir>/seed-<s>.dump.jsonl (Observables after placing and
// after every turn) and, with --record, <out-dir>/seed-<s>.case.jsonl.
// Formats: CASE_FORMAT.md and DUMP_FORMAT.md next to this file.
//
// How draws are keyed (ADR 0007, "Replay unit and draw key"): calls that
// cross object files are wrapped at link time (-Wl,--wrap, see build.sh),
// and a wrapper opens a replay unit when BN calls it from the place in the
// turn that starts one. Where the call came from is read from the return
// address, resolved by one addr2line process for the recorder's own image
// (cached per address). Virtual calls can't be wrapped that way; the few
// Monsters needs (Combat) are wrapped by patching the vtables at start.

#include "draw_recorder.h"

#include "action_time_scale.h"
#include "avatar.h"
#include "ballistics.h"
#include "cached_options.h"
#include "calendar.h"
#include "catalua_hooks.h"
#include "color.h"
#include "creature.h"
#include "creature_tracker.h"
#include "damage.h"
#include "debug.h"
#include "dispersion.h"
#include "effect.h"
#include "filesystem.h"
#include "flag.h"
#include "gun_mode.h"
#include "skill.h"
#include "game.h"
#include "init.h"
#include "item.h"
#include "item_group.h"
#include "language.h"
#include "loading_ui.h"
#include "map/map.h"
#include "map/mapbuffer.h"
#include "map/mapdata.h"
#include "map/submap.h"
#include "trap.h"
#include "messages.h"
#include "monfaction.h"
#include "mongroup.h"
#include "monster.h"
#include "npc.h"
#include "monster_plan.h"
#include "mtype.h"
#include "options.h"
#include "overmap.h"
#include "overmapbuffer.h"
#include "path_info.h"
#include "pathfinding.h"
#include "projectile.h"
#include "rng.h"
#include "scent_map.h"
#include "sounds.h"
#include "type_id.h"
#include "weather/weather.h"
#include "worldfactory.h"

#include <sys/mman.h>
#include <sys/wait.h>
#include <unistd.h>

#include <algorithm>
#include <cinttypes>
#include <cstdio>
#include <cstdlib>
#include <cstring>
#include <fstream>
#include <map>
#include <memory>
#include <optional>
#include <set>
#include <sstream>
#include <stdexcept>
#include <string>
#include <unordered_map>
#include <vector>

extern "C" char __executable_start; // NOLINT: linker-provided, base of the image

// A frozen wall clock (#30): Lua seeds its string hashes from time(NULL)
// when BN makes its Lua state, and Lua allocates from BN's heap, so the
// heap layout, and with it the heap-address order of the live faction sets,
// would follow the clock. This overrides libc's time() for the whole binary;
// BN's source is untouched. 2026-06-01 00:00 UTC, as tools/bench does.
extern "C" time_t time( time_t *out ) noexcept
{
    const time_t frozen = 1780272000;
    if( out != nullptr ) {
        *out = frozen;
    }
    return frozen;
}

// ---- reaching private members without editing BN headers --------------------
// The explicit-instantiation idiom: naming a private member in an explicit
// template instantiation is allowed, and the friend function hands the
// member pointer out.
namespace
{
template<typename Tag, typename Tag::type Member>
struct robber {
    friend typename Tag::type get( Tag ) {
        return Member;
    }
};
struct zg_tag {
    using type = std::multimap<tripoint_om_sm, mongroup> overmap::*;
    friend type get( zg_tag );
};
template struct robber<zg_tag, &overmap::zg>;
struct monster_map_tag {
    using type = pimpl<std::unordered_multimap<tripoint_om_sm, monster>> overmap::*;
    friend type get( monster_map_tag );
};
template struct robber<monster_map_tag, &overmap::monster_map>;
struct add_mon_group_tag {
    using type = void ( overmap::* )( const mongroup & );
    friend type get( add_mon_group_tag );
};
template struct robber<add_mon_group_tag, &overmap::add_mon_group>;
struct overmaps_near_tag {
    using type = std::vector<overmap *> ( overmapbuffer::* )( const tripoint_abs_sm &, int );
    friend type get( overmaps_near_tag );
};
template struct robber<overmaps_near_tag, &overmapbuffer::get_overmaps_near>;
struct monmove_tag {
    using type = void ( game::* )( monster_activity_ai_mode, activity_monmove_cache * );
    friend type get( monmove_tag );
};
template struct robber<monmove_tag, &game::monmove>;
// monster::dead, which only die() sets (is_dead() also counts hit points
// at 0 or less, before die() runs).
struct monster_dead_tag {
    using type = bool monster::*;
    friend type get( monster_dead_tag );
};
template struct robber<monster_dead_tag, &monster::dead>;
struct bubble_submaps_tag {
    using type = tripoint_range<tripoint_bub_sm> ( map::* )() const;
    friend type get( bubble_submaps_tag );
};
template struct robber<bubble_submaps_tag, &map::bubble_submaps>;
// npc::attitude, set directly on a placed NPC (#56): set_attitude would
// write messages.
struct npc_attitude_tag {
    using type = npc_attitude npc::*;
    friend type get( npc_attitude_tag );
};
template struct robber<npc_attitude_tag, &npc::attitude>;

std::multimap<tripoint_om_sm, mongroup> &groups_of( overmap &om )
{
    return om.*get( zg_tag() );
}
std::unordered_multimap<tripoint_om_sm, monster> &despawned_of( overmap &om )
{
    return *( om.*get( monster_map_tag() ) );
}
} // namespace

namespace
{

[[noreturn]] void fail( const std::string &why )
{
    std::fflush( nullptr );
    std::fprintf( stderr, "monsters_recorder: %s\n", why.c_str() );
    std::fflush( nullptr );
    std::_Exit( 3 );
}

std::string quote( const std::string &s )
{
    std::string out = "\"";
    for( const char c : s ) {
        if( c == '"' || c == '\\' ) {
            out += '\\';
            out += c;
        } else if( static_cast<unsigned char>( c ) < 0x20 ) {
            char buf[8];
            std::snprintf( buf, sizeof( buf ), "\\u%04x", c );
            out += buf;
        } else {
            out += c;
        }
    }
    return out + "\"";
}
std::string b( bool v )
{
    return v ? "true" : "false";
}
std::string num( double v )
{
    char buf[40];
    std::snprintf( buf, sizeof( buf ), "%.17g", v );
    return buf;
}
std::string xyz( const tripoint_abs_ms &p )
{
    return "[" + std::to_string( p.x() ) + "," + std::to_string( p.y() ) + "," +
           std::to_string( p.z() ) + "]";
}
std::string xyz( const tripoint_bub_ms &p )
{
    return xyz( bub_to_abs( p ) );
}
std::string xyz( const tripoint_abs_sm &p )
{
    return "[" + std::to_string( p.x() ) + "," + std::to_string( p.y() ) + "," +
           std::to_string( p.z() ) + "]";
}
int turn_now()
{
    return to_turns<int>( calendar::turn - calendar::turn_zero );
}

// ---- where a call came from ----------------------------------------------------
// One addr2line process over the recorder's own image, asked one return
// address at a time and cached. Frames come innermost first; the last is the
// function the address lies in.
std::string self_exe;
struct frame {
    std::string function;
    std::string file;
    int line = 0;
};
class resolver
{
    public:
        const std::vector<frame> &frames( uintptr_t pc ) {
            const auto found = cache_.find( pc );
            if( found != cache_.end() ) {
                return found->second;
            }
            start();
            // addr2line wants the call instruction, not the return address.
            std::fprintf( to_, "0x%" PRIxPTR "\n0\n", pc - 1 );
            std::fflush( to_ );
            std::vector<frame> out;
            char line[8192];
            if( std::fgets( line, sizeof( line ), from_ ) == nullptr ) {
                fail( "addr2line died" );
            }
            while( true ) {
                if( std::fgets( line, sizeof( line ), from_ ) == nullptr ) {
                    fail( "addr2line died" );
                }
                std::string function( line );
                function.erase( function.find_last_not_of( '\n' ) + 1 );
                if( function.rfind( "0x0000000000000000", 0 ) == 0 ) {
                    // The sentinel's own two lines.
                    std::fgets( line, sizeof( line ), from_ );
                    std::fgets( line, sizeof( line ), from_ );
                    break;
                }
                if( std::fgets( line, sizeof( line ), from_ ) == nullptr ) {
                    fail( "addr2line died" );
                }
                std::string loc( line );
                loc.erase( loc.find_last_not_of( '\n' ) + 1 );
                loc = loc.substr( 0, loc.find( " (discriminator" ) );
                frame f;
                f.function = function;
                const auto colon = loc.rfind( ':' );
                f.file = loc.substr( 0, colon );
                f.line = colon == std::string::npos ? 0 : std::atoi( loc.c_str() + colon + 1 );
                out.push_back( f );
            }
            return cache_.emplace( pc, out ).first->second;
        }
        // The function the return address lies in, as addr2line names it.
        std::string caller( uintptr_t pc ) {
            const auto &f = frames( pc );
            return f.empty() ? std::string() : f.back().function;
        }
        // The innermost frame that is game code (not rng.h, not libstdc++).
        frame site( uintptr_t pc ) {
            for( const frame &f : frames( pc ) ) {
                if( f.file.find( "/src/" ) != std::string::npos &&
                    f.file.find( "src/rng.h" ) == std::string::npos ) {
                    return f;
                }
            }
            return frame();
        }
    private:
        void start() {
            if( to_ != nullptr ) {
                return;
            }
            int in[2];
            int out[2];
            if( pipe( in ) != 0 || pipe( out ) != 0 ) {
                fail( "cannot make pipes for addr2line" );
            }
            const pid_t pid = fork();
            if( pid == 0 ) {
                dup2( in[0], 0 );
                dup2( out[1], 1 );
                close( in[1] );
                close( out[0] );
                execlp( "addr2line", "addr2line", "-a", "-f", "-C", "-i", "-e", self_exe.c_str(),
                        static_cast<char *>( nullptr ) );
                _exit( 127 );
            }
            close( in[0] );
            close( out[1] );
            to_ = fdopen( in[1], "w" );
            from_ = fdopen( out[0], "r" );
        }
        std::FILE *to_ = nullptr;
        std::FILE *from_ = nullptr;
        std::unordered_map<uintptr_t, std::vector<frame>> cache_;
};
resolver *where = nullptr;

uintptr_t rel( void *ret_addr )
{
    return reinterpret_cast<uintptr_t>( ret_addr ) - reinterpret_cast<uintptr_t>( &__executable_start );
}
bool called_from( void *ret_addr, const char *function_prefix )
{
    return where->caller( rel( ret_addr ) ).rfind( function_prefix, 0 ) == 0;
}

// ---- the layout -------------------------------------------------------------
// Layout tiles are relative to the player, who stands where the bubble is
// centred on them: bubble tile BUB0 + (x, y). Horde positions are submaps
// from the player's submap.
tripoint_bub_ms BUB0{ 66, 66, 0 };
// The bubble's north-west submap; a layout's `origin` moves it.
point_abs_sm BUBBLE_ORIGIN{ 175, 175 };

// A placed NPC's hit points on every body part, unless the layout says
// otherwise: enough that none dies while a case records (#56).
constexpr int NPC_HP = 10000;
// The layout's NPCs as placed this seed, numbered from 1 in the layout's
// order: a creature in a call names a placed NPC by that number (`npc`).
std::map<const npc *, int> npc_numbers;
std::vector<shared_ptr_fast<npc>> placed_npcs;
// True while the layout's NPCs are placed: placing one must draw nothing.
bool placing_npcs = false;

struct layout {
    int clock = 3600;
    int turns = 10; // the default --turns
    std::string default_ter = "t_dirt";
    struct cell {
        int x = 0;
        int y = 0;
        int z = 0;
        std::string id;
    };
    std::vector<cell> ters;
    std::vector<cell> furns;
    std::vector<cell> traps;
    // `field <x> <y> <field_id> [intensity]`: a field laid on a tile (#40).
    // The recorder runs no field processing, so it stays as laid.
    struct field_cell {
        cell at;
        int intensity = 1;
    };
    std::vector<field_cell> fields;
    struct mon {
        cell at;
        std::optional<int> hp;
        std::optional<int> friendly;
        std::optional<int> moves;
        struct eff {
            std::string id;
            int turns;
            int intensity;
        };
        std::vector<eff> effects;
    };
    std::vector<mon> mons;
    // `npc <x> <y> [faction=<id>] [hostile] [hallucination] [hp=<n>]` (#56):
    // a bare NPC that never acts, its fields set directly.
    struct npc_cell {
        cell at;
        std::string faction;
        bool hostile = false;
        bool hallucination = false;
        int hp = NPC_HP;
    };
    std::vector<npc_cell> npcs;
    struct sound {
        int turn;
        int x;
        int y;
        int z = 0;
        int volume;
        std::string category;
        std::string description;
    };
    std::vector<sound> sounds;
    struct horde {
        int dx;
        int dy;
        std::string group;
        int population;
        std::string behaviour;
        std::optional<int> interest;
        std::optional<point> target;
        std::vector<std::string> members;
        // A `group` directive: a group that is not a Horde (it never moves).
        bool standing = false;
        // `dying`: the group dies out (BN sets it on a queen's death).
        bool dying = false;
    };
    std::vector<horde> hordes;
    // `player_effect <id> <turns> [intensity]`: an effect on the player as the
    // case starts (#40: `grabbing`, so a monster next to it is held).
    std::vector<mon::eff> player_effects;
    // `player <turn> <x> <y>`: the player stands on layout tile (x, y) from
    // that turn on, and BN's game::update_map shifts the bubble after it.
    struct move {
        int turn;
        int x;
        int y;
    };
    std::vector<move> moves;
    // `clock_jump <turn> <to>`: after that turn, the clock jumps to turn
    // <to>, which is the next turn recorded.
    std::map<int, int> clock_jumps;
    // `uniform <dx> <dy> <ter_id>`: the submap (from the player's) is all
    // that terrain, and uniform.
    std::vector<cell> uniforms;
    // Overmap terrain set on the overmap tile holding a submap from the
    // player's (x, y: submaps).
    std::vector<cell> omts;
    bool wander_spawns = false;
};

std::pair<std::string, std::string> key_value( const std::string &token )
{
    const auto eq = token.find( '=' );
    if( eq == std::string::npos ) {
        throw std::runtime_error( "expected key=value, got " + token );
    }
    return { token.substr( 0, eq ), token.substr( eq + 1 ) };
}

layout read_layout( const std::string &path )
{
    std::ifstream in( path );
    if( !in ) {
        throw std::runtime_error( "cannot open layout " + path );
    }
    layout L;
    std::string line;
    while( std::getline( in, line ) ) {
        const auto hash = line.find( '#' );
        if( hash != std::string::npos ) {
            line.erase( hash );
        }
        std::istringstream ss( line );
        std::string kw;
        if( !( ss >> kw ) ) {
            continue;
        }
        if( kw == "turns" ) {
            ss >> L.turns;
        } else if( kw == "clock" ) {
            ss >> L.clock;
        } else if( kw == "ter" ) {
            std::string a;
            ss >> a;
            if( a == "all" ) {
                ss >> L.default_ter;
            } else {
                layout::cell c;
                c.x = std::stoi( a );
                ss >> c.y >> c.id;
                // An optional z=<n> before the id: the tile's level (a roof
                // over a tile, at z=1, makes it indoors).
                if( c.id.rfind( "z=", 0 ) == 0 ) {
                    c.z = std::stoi( c.id.substr( 2 ) );
                    ss >> c.id;
                }
                L.ters.push_back( c );
            }
        } else if( kw == "furn" || kw == "trap" ) {
            layout::cell c;
            ss >> c.x >> c.y >> c.id;
            ( kw == "furn" ? L.furns : L.traps ).push_back( c );
        } else if( kw == "field" ) {
            layout::field_cell f;
            ss >> f.at.x >> f.at.y >> f.at.id;
            int intensity = 0;
            if( ss >> intensity ) {
                f.intensity = intensity;
            }
            L.fields.push_back( f );
        } else if( kw == "monster" ) {
            layout::mon m;
            ss >> m.at.x >> m.at.y >> m.at.id;
            std::string token;
            while( ss >> token ) {
                const auto [k, v] = key_value( token );
                if( k == "hp" ) {
                    m.hp = std::stoi( v );
                } else if( k == "friendly" ) {
                    m.friendly = std::stoi( v );
                } else if( k == "moves" ) {
                    m.moves = std::stoi( v );
                } else if( k == "effect" ) {
                    // effect=<id>:<turns>:<intensity>
                    std::istringstream es( v );
                    layout::mon::eff e;
                    std::string turns;
                    std::string intensity;
                    std::getline( es, e.id, ':' );
                    std::getline( es, turns, ':' );
                    std::getline( es, intensity, ':' );
                    e.turns = std::stoi( turns );
                    e.intensity = intensity.empty() ? 1 : std::stoi( intensity );
                    m.effects.push_back( e );
                } else {
                    throw std::runtime_error( "unknown monster option " + k );
                }
            }
            L.mons.push_back( m );
        } else if( kw == "npc" ) {
            layout::npc_cell n;
            ss >> n.at.x >> n.at.y;
            std::string token;
            while( ss >> token ) {
                if( token == "hostile" ) {
                    n.hostile = true;
                    continue;
                }
                if( token == "hallucination" ) {
                    n.hallucination = true;
                    continue;
                }
                const auto [k, v] = key_value( token );
                if( k == "faction" ) {
                    n.faction = v;
                } else if( k == "hp" ) {
                    n.hp = std::stoi( v );
                } else {
                    throw std::runtime_error( "unknown npc option " + k );
                }
            }
            L.npcs.push_back( n );
        } else if( kw == "sound" ) {
            layout::sound s;
            ss >> s.turn >> s.x >> s.y;
            // An optional z=<n> after the tile: the sound's level (default 0).
            std::string volume;
            ss >> volume;
            if( volume.rfind( "z=", 0 ) == 0 ) {
                s.z = std::stoi( volume.substr( 2 ) );
                ss >> volume;
            }
            s.volume = std::stoi( volume );
            ss >> s.category;
            std::getline( ss, s.description );
            s.description.erase( 0, s.description.find_first_not_of( ' ' ) );
            L.sounds.push_back( s );
        } else if( kw == "horde" || kw == "group" ) {
            layout::horde h;
            h.standing = kw == "group";
            ss >> h.dx >> h.dy >> h.group >> h.population;
            std::string token;
            while( ss >> token ) {
                if( token == "dying" ) {
                    h.dying = true;
                    continue;
                }
                const auto [k, v] = key_value( token );
                if( k == "behaviour" ) {
                    h.behaviour = v;
                } else if( k == "interest" ) {
                    h.interest = std::stoi( v );
                } else if( k == "target" ) {
                    const auto comma = v.find( ',' );
                    h.target = point( std::stoi( v.substr( 0, comma ) ), std::stoi( v.substr( comma + 1 ) ) );
                } else if( k == "member" ) {
                    h.members.push_back( v );
                } else {
                    throw std::runtime_error( "unknown horde option " + k );
                }
            }
            L.hordes.push_back( h );
        } else if( kw == "omt" ) {
            layout::cell c;
            ss >> c.x >> c.y >> c.id;
            L.omts.push_back( c );
        } else if( kw == "origin" ) {
            int x = 0;
            int y = 0;
            ss >> x >> y;
            BUBBLE_ORIGIN = point_abs_sm( x, y );
        } else if( kw == "wander_spawns" ) {
            L.wander_spawns = true;
        } else if( kw == "player_effect" ) {
            layout::mon::eff e;
            ss >> e.id >> e.turns;
            if( !( ss >> e.intensity ) ) {
                e.intensity = 1;
            }
            L.player_effects.push_back( e );
        } else if( kw == "player" ) {
            layout::move mv;
            ss >> mv.turn >> mv.x >> mv.y;
            L.moves.push_back( mv );
        } else if( kw == "clock_jump" ) {
            int turn = 0;
            int to = 0;
            ss >> turn >> to;
            if( to <= turn + 1 ) {
                throw std::runtime_error( "a clock_jump must go forward" );
            }
            L.clock_jumps[turn] = to;
        } else if( kw == "uniform" ) {
            layout::cell c;
            ss >> c.x >> c.y >> c.id;
            L.uniforms.push_back( c );
        } else {
            throw std::runtime_error( "bad layout directive: " + kw );
        }
    }
    return L;
}

sounds::sound_t sound_category( const std::string &name )
{
    static const std::map<std::string, sounds::sound_t> names = {
        { "background", sounds::sound_t::background }, { "weather", sounds::sound_t::weather },
        { "music", sounds::sound_t::music }, { "movement", sounds::sound_t::movement },
        { "speech", sounds::sound_t::speech }, { "electronic_speech", sounds::sound_t::electronic_speech },
        { "activity", sounds::sound_t::activity }, { "destructive_activity", sounds::sound_t::destructive_activity },
        { "alarm", sounds::sound_t::alarm }, { "combat", sounds::sound_t::combat },
        { "alert", sounds::sound_t::alert }, { "order", sounds::sound_t::order },
    };
    const auto found = names.find( name );
    if( found == names.end() ) {
        throw std::runtime_error( "unknown sound category " + name );
    }
    return found->second;
}
std::string sound_category_name( sounds::sound_t c )
{
    static const char *names[] = { "background", "weather", "music", "movement", "speech",
                                   "electronic_speech", "activity", "destructive_activity", "alarm",
                                   "combat", "alert", "order"
                                 };
    const int i = static_cast<int>( c );
    return i >= 0 && i < 12 ? names[i] : "unknown";
}

// ---- the turn's state, for keying draws ----------------------------------------
enum class turn_phase { outside, before, lifecycle, plan, act };

struct turn_state {
    turn_phase phase = turn_phase::outside;
    // Identities for the turn: a monster's tile when the snapshot is taken.
    std::unordered_map<const monster *, tripoint_abs_ms> snapshot;
    const monster *lifecycle_current = nullptr;
    std::unordered_map<const monster *, int> iterations;
    std::map<std::string, int> deaths_at;
    std::map<std::string, int> visits;
    int monsters_at_start = 0;
    int added = 0;
    int added_in_lifecycle = 0;
    bool in_process_sounds = false;
    int last_signal_sound = 0;
    bool observing = false;
};
turn_state T;

bool recording()
{
    return draw_recorder::active() && !T.observing;
}

std::string identity( const monster &m )
{
    const auto snap = T.snapshot.find( &m );
    if( snap != T.snapshot.end() ) {
        return "\"monster\":" + xyz( snap->second );
    }
    return "\"monster\":" + xyz( m.abs_pos() );
}
std::string identity_object( const monster &m )
{
    return "{" + identity( m ) + "}";
}
std::string creature_ref( const Creature *c )
{
    if( c == nullptr ) {
        return "null";
    }
    if( c->is_avatar() ) {
        return "{\"player\":true,\"at\":" + xyz( c->abs_pos() ) + "}";
    }
    if( const monster *m = dynamic_cast<const monster *>( c ) ) {
        return identity_object( *m );
    }
    std::string number;
    if( const npc *guy = dynamic_cast<const npc *>( c ) ) {
        const auto found = npc_numbers.find( guy );
        if( found != npc_numbers.end() ) {
            number = ",\"npc\":" + std::to_string( found->second );
        }
    }
    return "{\"character\":" + quote( c->disp_name() ) + number + ",\"at\":" + xyz( c->abs_pos() ) + "}";
}

void open_unit( const std::string &key )
{
    const int visit = T.visits[key]++;
    draw_recorder::enter_unit( key + ",\"visit\":" + std::to_string( visit ) );
}
// The Arbitrary order of a monster type's species (ADR 0007): BN keeps them
// in a std::set ordered by interned string id, which follows the order the
// ids were first interned, not their text. Recorded once per case for each
// type, outside any unit, before any unit names a monster of the type.
std::set<std::string> species_noted;
void note_species( const mtype &type )
{
    if( !draw_recorder::active() || !species_noted.insert( type.id.str() ).second ) {
        return;
    }
    std::string order;
    for( const species_id &s : type.species ) {
        order += ( order.empty() ? "" : "," ) + quote( s.str() );
    }
    draw_recorder::mark( "order", "\"what\":\"species\",\"type\":" + quote( type.id.str() ) +
                         ",\"species\":[" + order + "]" );
}
void note_species_of_live_monsters()
{
    for( monster &z : g->all_monsters() ) {
        if( !z.is_dead() ) {
            note_species( *z.type );
        }
    }
}
// A monster unit's identity, once its type's species order is in the case.
// A monster whose type first shows up inside a unit (one born in lifecycle,
// of a new type) could walk its species before the order is recorded: abort.
std::string unit_identity( const monster &m )
{
    if( draw_recorder::active() && species_noted.count( m.type->id.str() ) == 0 ) {
        fail( "a " + m.type->id.str() + " is in a unit before its species order is recorded: not a "
              "recordable case" );
    }
    return identity( m );
}
std::string turn_key()
{
    return "\"turn\":" + std::to_string( turn_now() );
}

void take_snapshot()
{
    T.snapshot.clear();
    for( monster &m : g->all_monsters() ) {
        if( !m.is_dead() ) {
            T.snapshot[&m] = m.abs_pos();
        }
    }
}

void open_lifecycle( const monster &m )
{
    if( T.phase == turn_phase::before ) {
        take_snapshot();
        T.phase = turn_phase::lifecycle;
    }
    if( T.phase != turn_phase::lifecycle || T.lifecycle_current == &m ) {
        return;
    }
    T.lifecycle_current = &m;
    open_unit( turn_key() + "," + unit_identity( m ) + ",\"phase\":\"lifecycle\"" );
}

// ADR 0007's assertion: the action budget never cuts. Eligible monsters are
// at most the snapshot and lifecycle's newborns, and the budget is at least
// the larger of LOD_ACTION_BUDGET and the snapshot (level of detail off).
void check_budget()
{
    if( T.added_in_lifecycle > 0 &&
        T.monsters_at_start + T.added_in_lifecycle > std::max( lod_action_budget, T.monsters_at_start ) ) {
        fail( "the action budget can cut this turn (" + std::to_string( T.monsters_at_start ) + " + " +
              std::to_string( T.added_in_lifecycle ) + " monsters, budget " +
              std::to_string( lod_action_budget ) + "): not a recordable case" );
    }
}

// ---- Horde passes ------------------------------------------------------------
// A Horde's draws are keyed (turn, move or signal with the sound's index,
// overmap, overmap-local submap, index among the groups there). BN makes no
// call per Horde that crosses object files before its first draw, so the
// recorder lists the Hordes the pass will visit, in BN's order, from the
// overmap's groups when the pass starts, and the draw hook starts the next
// Horde's unit at the draw that opens a Horde's turn, told by its call site.
struct horde_visit {
    std::string key;
    overmap *om = nullptr;
    tripoint_om_sm local;
};
struct horde_pass {
    bool active = false;
    bool signal = false;
    std::vector<horde_visit> visits;
    size_t next = 0;
    // move: 'n' none yet, 'a' behaviour picked, 'c' wander target, 'd' move roll
    char state = 'n';
    // The overmap's monsters taken back may join Hordes (WANDER_SPAWNS)
    // after the moves: their unit's key and the `joining` order, and
    // whether the unit is open yet.
    std::string join_key;
    std::string joining_order;
    bool joining = false;
};
horde_pass H;

std::string horde_key( const overmap &om, const tripoint_om_sm &local, int index, const std::string &kind )
{
    return turn_key() + ",\"horde\":" + kind + ",\"overmap\":[" + std::to_string( om.pos().x() ) + "," +
           std::to_string( om.pos().y() ) + "],\"submap\":[" + std::to_string( local.x() ) + "," +
           std::to_string( local.y() ) + "," + std::to_string( local.z() ) + "],\"index\":" +
           std::to_string( index );
}

// Every group at a position counts toward the index, hordes or not.
std::map<const mongroup *, int> indices_at_positions( overmap &om )
{
    std::map<const mongroup *, int> out;
    std::map<tripoint_om_sm, int> counts;
    for( auto &entry : groups_of( om ) ) {
        out[&entry.second] = counts[entry.first]++;
    }
    return out;
}

void open_join_unit()
{
    H.joining = true;
    draw_recorder::enter_unit( H.join_key );
    draw_recorder::mark( "order", H.joining_order );
}

void open_next_horde()
{
    if( H.next >= H.visits.size() ) {
        fail( "a Horde pass drew for more Hordes than it visits" );
    }
    draw_recorder::enter_unit( H.visits[H.next++].key );
}

void horde_draw_hook( uintptr_t pc, const char *fn )
{
    if( placing_npcs ) {
        const frame f = where->site( pc );
        fail( std::string( "placing an NPC drew " ) + fn + " at " + f.file + ":" + std::to_string( f.line ) );
    }
    if( !H.active || H.joining ) {
        return;
    }
    const frame f = where->site( pc );
    const std::string file = f.file.substr( f.file.find_last_of( '/' ) + 1 );
    const std::string helper( fn );
    if( file != "overmap.cpp" ) {
        fail( "a Horde pass drew from " + f.file + ":" + std::to_string( f.line ) +
              ", not a Horde rule the recorder knows" );
    }
    if( !H.signal ) {
        // overmap::move_hordes and mongroup::wander at the Baseline.
        if( helper == "one_in" && f.line == 3840 ) {
            open_next_horde();
            H.state = 'a';
        } else if( helper == "rng" && ( f.line == 3813 || f.line == 3814 || f.line == 3819 || f.line == 3820 ) ) {
            if( H.state == 'n' || H.state == 'd' ) {
                open_next_horde();
            }
            H.state = 'c';
        } else if( helper == "one_in" && f.line == 3907 ) {
            if( H.state == 'n' || H.state == 'd' ) {
                open_next_horde();
            }
            H.state = 'd';
            // The move roll's chance comes from the overmap terrain under
            // the Horde (World generation's), read just before it.
            const horde_visit &v = H.visits[H.next - 1];
            draw_recorder::mark( "call", "\"port\":\"WorldGeneration\",\"fn\":\"overmap::ter\",\"at\":" +
                                 xyz( project_combine( v.om->pos(), v.local ) ) + ",\"r\":" +
                                 quote( v.om->ter( project_to<coords::omt>( v.local ) ).id().str() ) );
        } else if( helper == "rng" && f.line == 3907 && H.state == 'd' ) {
            // the move roll's interest and speed draws
        } else {
            fail( "unknown Horde move draw " + helper + " at overmap.cpp:" + std::to_string( f.line ) );
        }
    } else {
        // overmap::signal_hordes at the Baseline.
        if( helper == "rng" && f.line == 4099 ) {
            open_next_horde();
            H.state = 's';
        } else if( helper == "rng" && f.line == 4110 && H.state == 's' ) {
            // the interest a Horde already on the source gains
        } else {
            fail( "unknown Horde signal draw " + helper + " at overmap.cpp:" + std::to_string( f.line ) );
        }
    }
}

// ---- Observables and events --------------------------------------------------
std::string attitude_name( monster_attitude a )
{
    switch( a ) {
        case MATT_FRIEND:
            return "friendly";
        case MATT_FPASSIVE:
            return "passive";
        case MATT_FLEE:
            return "fleeing";
        case MATT_IGNORE:
            return "ignoring";
        case MATT_FOLLOW:
            return "tracking";
        case MATT_ATTACK:
            return "hostile";
        case MATT_ZLAVE:
            return "zombie_slave";
        default:
            return "unknown";
    }
}

std::string monster_observable( monster &m )
{
    std::vector<std::string> effects;
    for( const auto &by_type : m.get_effects() ) {
        for( const auto &by_part : by_type.second ) {
            const effect &e = by_part.second;
            effects.push_back( "[" + quote( by_type.first.str() ) + "," + std::to_string( e.get_intensity() ) +
                               "," + b( e.get_effect_type()->is_show_in_info() ) + "]" );
        }
    }
    std::sort( effects.begin(), effects.end() );
    std::string list;
    for( const auto &e : effects ) {
        list += ( list.empty() ? "" : "," ) + e;
    }
    return "\"at\":" + xyz( m.abs_pos() ) + ",\"type\":" + quote( m.type->id.str() ) + ",\"hp\":" +
           std::to_string( m.get_hp() ) + ",\"facing\":" + quote( m.facing == FD_LEFT ? "left" : "right" ) +
           ",\"attitude\":" + quote( attitude_name( m.attitude( &get_avatar() ) ) ) + ",\"effects\":[" +
           list + "],\"dead\":" + b( m.is_dead() );
}

std::vector<overmap *> overmaps_near_player()
{
    overmapbuffer &buffer = get_overmapbuffer( get_avatar().get_dimension() );
    return ( buffer.*get( overmaps_near_tag() ) )( tripoint_abs_sm( get_avatar().abs_sm_pos() ), g_mapsize * 2 );
}

std::string horde_observable( overmap &om, const tripoint_om_sm &local, int index, const mongroup &mg )
{
    return "\"overmap\":[" + std::to_string( om.pos().x() ) + "," + std::to_string( om.pos().y() ) +
           "],\"submap\":[" + std::to_string( local.x() ) + "," + std::to_string( local.y() ) + "," +
           std::to_string( local.z() ) + "],\"index\":" + std::to_string( index ) + ",\"at\":" +
           xyz( mg.abs_pos ) + ",\"group\":" + quote( mg.type.str() ) + ",\"horde\":" + b( mg.horde ) +
           ",\"population\":" + std::to_string( mg.population ) + ",\"monsters\":" +
           std::to_string( mg.monsters.size() );
}

std::vector<std::string> turn_events;
std::FILE *dump_out = nullptr;

void event( const std::string &label, const std::string &body )
{
    if( !recording() ) {
        return;
    }
    draw_recorder::mark( label, body );
    turn_events.push_back( "{\"k\":" + quote( label ) + ",\"turn\":" + std::to_string( turn_now() ) + "," + body +
                           "}" );
}

void write_observables( int turn )
{
    T.observing = true;
    draw_recorder::pause();
    std::vector<std::pair<tripoint_abs_ms, std::string>> rows;
    for( monster &m : g->all_monsters() ) {
        rows.emplace_back( m.abs_pos(), monster_observable( m ) );
    }
    std::sort( rows.begin(), rows.end() );
    std::fprintf( dump_out, "{\"k\":\"dump\",\"format\":\"bn-monsters-dump/1\",\"turn\":%d,\"monsters\":%zu}\n",
                  turn, rows.size() );
    for( const auto &row : rows ) {
        std::fprintf( dump_out, "{\"k\":\"monster\",%s}\n", row.second.c_str() );
    }
    for( overmap *om : overmaps_near_player() ) {
        const auto indices = indices_at_positions( *om );
        for( auto &entry : groups_of( *om ) ) {
            std::fprintf( dump_out, "{\"k\":\"horde\",%s}\n",
                          horde_observable( *om, entry.first, indices.at( &entry.second ), entry.second ).c_str() );
        }
    }
    for( const auto &e : turn_events ) {
        std::fprintf( dump_out, "%s\n", e.c_str() );
    }
    turn_events.clear();
    draw_recorder::resume();
    T.observing = false;
}

// ---- case context ---------------------------------------------------------------
std::string flags_json( const std::set<std::string> &flags )
{
    std::string out;
    for( const auto &f : flags ) {
        out += ( out.empty() ? "" : "," ) + quote( f );
    }
    return "[" + out + "]";
}

void write_context( const layout &L )
{
    std::set<std::string> ters{ L.default_ter };
    std::set<std::string> furns{ "f_null" };
    for( const auto &c : L.ters ) {
        ters.insert( c.id );
    }
    for( const auto &c : L.uniforms ) {
        ters.insert( c.id );
    }
    for( const auto &c : L.furns ) {
        furns.insert( c.id );
    }
    // What the layout's terrain and furniture turn into when a door opens
    // or closes or a basher breaks them, and so on (#40): a replay changes a
    // tile to it, so its definition is in the case too.
    std::vector<std::string> ter_todo( ters.begin(), ters.end() );
    while( !ter_todo.empty() ) {
        const ter_t &t = ter_str_id( ter_todo.back() ).obj();
        ter_todo.pop_back();
        for( const ter_str_id &next : {
                 t.open, t.close, t.bash.ter_set
             } ) {
            if( !next.is_null() && next.is_valid() && ters.insert( next.str() ).second ) {
                ter_todo.push_back( next.str() );
            }
        }
    }
    std::vector<std::string> furn_todo( furns.begin(), furns.end() );
    while( !furn_todo.empty() ) {
        const furn_t &t = furn_str_id( furn_todo.back() ).obj();
        furn_todo.pop_back();
        for( const furn_str_id &next : {
                 t.open, t.close, t.bash.furn_set
             } ) {
            if( !next.is_null() && next.is_valid() && furns.insert( next.str() ).second ) {
                furn_todo.push_back( next.str() );
            }
        }
    }
    for( const auto &id : ters ) {
        const ter_t &t = ter_str_id( id ).obj();
        // The terrain's own trap (a pit's), and whether BN's will_move_to
        // counts it as lava or an open pit (monmove.cpp:259-272, #40).
        std::string trap;
        if( t.trap != tr_null ) {
            const ::trap &tr = t.trap.obj();
            trap = ",\"trap\":" + quote( tr.id.str() ) + ",\"benign\":" + b( tr.is_benign() ) + ",\"avoidance\":" +
                   std::to_string( tr.get_avoidance() );
        }
        const ter_id tid = t.id.id();
        draw_recorder::mark( "ter_def", "\"id\":" + quote( id ) + ",\"movecost\":" + std::to_string( t.movecost ) +
                             ",\"flags\":" + flags_json( t.get_flags() ) + trap + ",\"lava\":" + b( tid == t_lava ) +
                             ",\"open_pit\":" + b( tid == t_pit || tid == t_pit_spiked || tid == t_pit_glass ) );
    }
    for( const auto &id : furns ) {
        const furn_t &t = furn_str_id( id ).obj();
        draw_recorder::mark( "furn_def", "\"id\":" + quote( id ) + ",\"movecost\":" + std::to_string( t.movecost ) +
                             ",\"flags\":" + flags_json( t.get_flags() ) );
    }
    map &m = get_map();
    draw_recorder::mark( "area", "\"origin\":" + xyz( BUB0 ) + ",\"default_ter\":" + quote( L.default_ter ) +
                         ",\"bubble\":[" + xyz( tripoint_bub_ms( 0, 0, 0 ) ) + "," +
                         xyz( tripoint_bub_ms( g_mapsize_x - 1, g_mapsize_y - 1, 0 ) ) + "]" );
    // A uniform submap's tiles first: the layout's `ter` tiles in it come
    // after, as lay_out sets them.
    const tripoint_abs_sm origin_sm = project_to<coords::sm>( bub_to_abs( BUB0 ) );
    for( const auto &c : L.uniforms ) {
        const tripoint_abs_ms nw = project_to<coords::ms>( origin_sm + tripoint( c.x, c.y, 0 ) );
        for( int x = 0; x < SEEX; ++x ) {
            for( int y = 0; y < SEEY; ++y ) {
                draw_recorder::mark( "tile", "\"at\":" + xyz( nw + point( x, y ) ) + ",\"ter\":" + quote( c.id ) );
            }
        }
    }
    for( const auto &c : L.ters ) {
        draw_recorder::mark( "tile", "\"at\":" + xyz( BUB0 + tripoint( c.x, c.y, c.z ) ) + ",\"ter\":" + quote( c.id ) );
    }
    for( const auto &c : L.furns ) {
        draw_recorder::mark( "tile", "\"at\":" + xyz( BUB0 + point( c.x, c.y ) ) + ",\"furn\":" + quote( c.id ) );
    }
    for( const auto &c : L.traps ) {
        const trap &tr = m.tr_at( BUB0 + point( c.x, c.y ) );
        draw_recorder::mark( "tile", "\"at\":" + xyz( BUB0 + point( c.x, c.y ) ) + ",\"trap\":" + quote( c.id ) +
                             ",\"benign\":" + b( tr.is_benign() ) + ",\"avoidance\":" + std::to_string( tr.get_avoidance() ) );
    }
    // A layout's fields (#40): what a monster weighing a step there reads
    // of them (monmove.cpp:283-299, Creature::is_dangerous_fields).
    for( const auto &f : L.fields ) {
        const field_type &ft = field_type_str_id( f.at.id ).id().obj();
        std::string immune;
        for( const mtype_id &mt : ft.immune_mtypes ) {
            immune += std::string( immune.empty() ? "" : "," ) + quote( mt.str() );
        }
        const tripoint_bub_ms at = BUB0 + point( f.at.x, f.at.y );
        draw_recorder::mark( "tile", "\"at\":" + xyz( at ) + ",\"field\":" + quote( f.at.id ) + ",\"intensity\":" +
                             std::to_string( m.get_field_intensity( at, field_type_str_id( f.at.id ).id() ) ) +
                             ",\"dangerous\":" + b( ft.is_dangerous() ) + ",\"fume\":" + b( ft.has_fume ) +
                             ",\"acid\":" + b( ft.has_acid ) + ",\"fire\":" + b( ft.has_fire ) + ",\"elec\":" +
                             b( ft.has_elec ) + ",\"immune\":[" + immune + "]" );
    }
    // World generation: the cities Hordes wander toward.
    for( overmap *om : overmaps_near_player() ) {
        for( const city &c : om->cities ) {
            draw_recorder::mark( "city", "\"overmap\":[" + std::to_string( om->pos().x() ) + "," +
                                 std::to_string( om->pos().y() ) + "],\"omt\":[" + std::to_string( c.pos.x() ) + "," +
                                 std::to_string( c.pos.y() ) + "],\"size\":" + std::to_string( c.size ) );
        }
    }
}

// The bubble's corners, after a `player` move shifted it.
void write_bubble()
{
    draw_recorder::mark( "bubble", turn_key() + ",\"corners\":[" + xyz( tripoint_bub_ms( 0, 0, 0 ) ) + "," +
                         xyz( tripoint_bub_ms( g_mapsize_x - 1, g_mapsize_y - 1, 0 ) ) + "]" );
}

void write_characters()
{
    T.observing = true;
    const std::string line = "\"turn\":" + std::to_string( turn_now() ) + ",\"player\":true,\"at\":" +
                             xyz( get_avatar().abs_pos() );
    T.observing = false;
    draw_recorder::mark( "character", line );
}

// ---- running a case ---------------------------------------------------------------
void init_headless( const std::string &bn_dir, const std::string &user_dir )
{
    // Mirrors init_global_game_state() in BN tests/test_main.cpp, as the
    // Fields recorder does.
    test_mode = true;
    setupDebug( DebugOutput::std_err );
    if( !remove_tree( user_dir ) || !assure_dir_exist( user_dir ) ) {
        throw std::runtime_error( "cannot reset user dir " + user_dir );
    }
    PATH_INFO::init_base_path( bn_dir + "/" );
    PATH_INFO::init_user_dir( user_dir + "/" );
    PATH_INFO::set_standard_filenames();
    PATH_INFO::set_config_dir( PATH_INFO::user_dir() + "config/" );
    assure_dir_exist( PATH_INFO::config_dir() );
    assure_dir_exist( PATH_INFO::savedir() );
    assure_dir_exist( PATH_INFO::templatedir() );
    init_language_system();
    get_options().init();
    get_options().load();
    init_colors();
    g = std::make_unique<game>();
    g->new_game = true;
    g->load_static_data();
    world_generator->set_active_world( nullptr );
    world_generator->init();
    WORLDINFO *world = world_generator->make_new_world( { mod_id( "bn" ) } );
    if( world == nullptr ) {
        throw std::runtime_error( "cannot make world" );
    }
    world_generator->set_active_world( world );
    calendar::set_eternal_season( get_option<bool>( "ETERNAL_SEASON" ) );
    calendar::set_season_length( get_option<int>( "SEASON_LENGTH" ) );
    loading_ui ui( false );
    init::load_world_modfiles( ui, g->get_active_world(), SAVE_ARTIFACTS );
    g->u = avatar();
    g->u.create( character_type::NOW );
    // The main map is the bubble's size, as game::setup makes it after
    // init_bubble_config: a map() would be MAPSIZE (35) submaps wide while
    // g_mapsize stays 11, and spawn into submaps outside the bubble.
    g->m = map( g_mapsize );
    disable_mapgen = true;
    g->m.load( BUBBLE_ORIGIN, false );
    get_weather().update_weather();

    // The Reference build settings (ADR 0007): single-threaded, level of
    // detail off, so every monster plans in full on the main engine.
    parallel_enabled = false;
    parallel_monster_planning = false;
    monster_lod_enabled = false;
}

int count_monsters()
{
    int n = 0;
    for( monster &z : g->all_monsters() ) {
        n += z.is_dead() ? 0 : 1;
    }
    return n;
}

// Submaps around the bubble made before the first seed, so that a layout's
// `player` move shifts the bubble onto ground laid out as the layout's
// default terrain, with nothing generated while the case records.
constexpr int MARGIN_SUBMAPS = 6;
std::optional<tripoint_abs_ms> ORIGIN_ABS;

void lay_out_margin( const layout &L )
{
    map &m = get_map();
    mapbuffer &buffer = m.get_mapbuffer();
    const point_abs_sm sub = m.get_abs_sub();
    const ter_id def = ter_str_id( L.default_ter ).id();
    for( int x = -MARGIN_SUBMAPS; x < g_mapsize + MARGIN_SUBMAPS; ++x ) {
        for( int y = -MARGIN_SUBMAPS; y < g_mapsize + MARGIN_SUBMAPS; ++y ) {
            if( x >= 0 && x < g_mapsize && y >= 0 && y < g_mapsize ) {
                continue;
            }
            for( int z = -OVERMAP_DEPTH; z <= OVERMAP_HEIGHT; ++z ) {
                submap *sm = buffer.get_submap( tripoint_abs_sm( sub.x() + x, sub.y() + y, z ),
                { .mode = mapbuffer_lookup_mode::load_or_generate } );
                if( sm == nullptr || z != 0 ) {
                    continue;
                }
                sm->spawns.clear();
                sm->set_all_ter( def );
                sm->set_all_furn( f_null );
                sm->set_all_traps( tr_null );
                sm->is_uniform = true;
            }
        }
    }
}

void lay_out( const layout &L )
{
    map &m = get_map();
    // Centre the bubble on the player, as the game keeps it; every seed on
    // the same ground, though the last seed's `player` moves shifted it.
    g->u.setpos( *ORIGIN_ABS );
    g->update_map( g->u );
    BUB0 = g->u.bub_pos();
    // Hordes: only the layout's groups, on the player's overmap.
    auto &buffer = get_overmapbuffer( get_avatar().get_dimension() );
    const tripoint_abs_sm origin_sm = project_to<coords::sm>( bub_to_abs( BUB0 ) );
    buffer.get( project_to<coords::om>( origin_sm.xy() ) );
    for( overmap *om : overmaps_near_player() ) {
        om->clear_mon_groups();
        despawned_of( *om ).clear();
    }
    for( const auto &h : L.hordes ) {
        const tripoint_abs_sm at = origin_sm + tripoint( h.dx, h.dy, 0 );
        mongroup mg( mongroup_id( h.group ), at, 1, h.population );
        mg.horde = !h.standing;
        mg.dying = h.dying;
        mg.horde_behaviour = h.behaviour;
        if( h.interest ) {
            mg.interest = *h.interest;
        }
        mg.target = h.target ? origin_sm + tripoint( h.target->x, h.target->y, 0 ) : at;
        for( const auto &id : h.members ) {
            mg.monsters.emplace_back( mtype_id( id ) );
        }
        overmap &om = buffer.get( project_to<coords::om>( at.xy() ) );
        ( om.*get( add_mon_group_tag() ) )( mg );
    }
    for( const auto &c : L.omts ) {
        const tripoint_abs_sm at = origin_sm + tripoint( c.x, c.y, 0 );
        buffer.ter_set( project_to<coords::omt>( at ), oter_id( c.id ) );
    }
    // Nothing but the layout's monsters: no spawn points left in the bubble's
    // submaps, at any level, and no monster from making the overmap.
    for( const tripoint_bub_sm &gp : ( m.*get( bubble_submaps_tag() ) )() ) {
        if( submap *sm = m.get_mapbuffer().lookup_submap_in_memory( map_local_to_abs( m, gp ) ) ) {
            sm->spawns.clear();
        }
    }
    g->clear_zombies();
    for( overmap *om : overmaps_near_player() ) {
        despawned_of( *om ).clear();
    }
    sounds::reset_sounds();
    Messages::clear_messages();
    const ter_id def = ter_str_id( L.default_ter ).id();
    for( int x = 0; x < g_mapsize_x; ++x ) {
        for( int y = 0; y < g_mapsize_y; ++y ) {
            const tripoint_bub_ms p( x, y, 0 );
            m.ter_set( p, def );
            m.furn_set( p, f_null );
            m.remove_trap( p );
            // No field left from the last seed (blood, a fire, #40).
            std::vector<field_type_id> left;
            for( const auto &entry : m.field_at( p ) ) {
                left.push_back( entry.first );
            }
            for( const field_type_id &id : left ) {
                m.remove_field( p, id );
            }
        }
    }
    // A uniform submap: one terrain all over, which BN's spawning checks by
    // its north-west tile alone (map.cpp:7868). The layout's `ter` tiles in
    // it are set after, and the submap stays flagged uniform.
    for( const auto &c : L.uniforms ) {
        const tripoint_abs_sm at = origin_sm + tripoint( c.x, c.y, 0 );
        const tripoint_bub_ms nw = abs_to_bub( project_to<coords::ms>( at ) );
        for( int x = 0; x < SEEX; ++x ) {
            for( int y = 0; y < SEEY; ++y ) {
                m.ter_set( nw + point( x, y ), ter_str_id( c.id ).id() );
            }
        }
    }
    for( const auto &c : L.ters ) {
        m.ter_set( BUB0 + tripoint( c.x, c.y, c.z ), ter_str_id( c.id ).id() );
    }
    for( const auto &c : L.furns ) {
        m.furn_set( BUB0 + point( c.x, c.y ), furn_str_id( c.id ).id() );
    }
    for( const auto &c : L.traps ) {
        m.trap_set( BUB0 + point( c.x, c.y ), trap_str_id( c.id ).id() );
    }
    for( const auto &e : L.player_effects ) {
        g->u.add_effect( efftype_id( e.id ), time_duration::from_turns( e.turns ), bodypart_str_id::NULL_ID(),
                         e.intensity );
    }
    for( const auto &f : L.fields ) {
        m.add_field( BUB0 + point( f.at.x, f.at.y ), field_type_str_id( f.at.id ).id(), f.intensity );
    }
    for( const auto &c : L.uniforms ) {
        if( submap *sm = m.get_mapbuffer().lookup_submap_in_memory( origin_sm + tripoint( c.x, c.y, 0 ) ) ) {
            sm->is_uniform = true;
        }
    }
    // The map's caches (light, outdoors, sight), as the game's earlier
    // turns would have built them: the first turn's spawning reads them
    // before its own turn builds them.
    m.build_map_cache( 0, false );
}

// Places the layout's monsters, each in its own `placed` unit keyed by its
// tile: BN's monster constructor draws each special attack's starting
// cooldown there (`monster.cpp:387`), and the spawn hooks run. The layout's
// own settings (hit points, friendliness, moves, effects) follow in the same
// unit (#41), after a `layout` mark that names them: a replay places the
// monster with them, and adding an effect processes it at once
// (`monster::process_one_effect`), which draws. They are the case's setup,
// not BN's placing, so no foreign call is recorded while they are set.
void place_monsters( const layout &L )
{
    for( const auto &mon : L.mons ) {
        const tripoint_bub_ms at = BUB0 + point( mon.at.x, mon.at.y );
        note_species( mtype_id( mon.at.id ).obj() );
        open_unit( "\"placed\":" + xyz( at ) );
        monster *z = g->place_critter_at( mtype_id( mon.at.id ), at );
        if( z == nullptr ) {
            throw std::runtime_error( "cannot place " + mon.at.id );
        }
        if( z->abs_pos() != bub_to_abs( at ) ) {
            fail( "a " + mon.at.id + " was placed at " + xyz( z->abs_pos() ) + ", not its layout tile " +
                  xyz( at ) );
        }
        if( !mon.hp && !mon.friendly && !mon.moves && mon.effects.empty() ) {
            draw_recorder::leave_unit();
            continue;
        }
        std::string settings = "\"hp\":" + std::to_string( mon.hp ? *mon.hp : z->get_hp() );
        if( mon.friendly ) {
            settings += ",\"friendly\":" + std::to_string( *mon.friendly );
        }
        if( mon.moves ) {
            settings += ",\"moves\":" + std::to_string( *mon.moves );
        }
        std::string effects;
        for( const auto &e : mon.effects ) {
            effects += std::string( effects.empty() ? "" : "," ) + "[" + quote( e.id ) + "," +
                       std::to_string( e.turns ) + "," + std::to_string( e.intensity ) + "]";
        }
        draw_recorder::mark( "layout", settings + ",\"effects\":[" + effects + "]" );
        T.observing = true;
        if( mon.hp ) {
            z->set_hp( *mon.hp );
        }
        if( mon.friendly ) {
            // As monster::make_pet does: a monster friendly to the player
            // counts in the player's monster faction (#56).
            z->friendly = *mon.friendly;
            z->get_mapbuffer().creature_tracker().update_faction( *z );
        }
        if( mon.moves ) {
            z->moves = *mon.moves;
        }
        for( const auto &e : mon.effects ) {
            z->add_effect( efftype_id( e.id ), time_duration::from_turns( e.turns ), bodypart_str_id::NULL_ID(),
                           e.intensity );
        }
        T.observing = false;
        draw_recorder::leave_unit();
    }
    T.visits.clear();
}

// Places the layout's NPCs (#56), each in its own `placed_npc` unit keyed by
// its tile, before the monsters: a bare NPC, no npc::randomize, its fields
// set directly, so placing it draws nothing (the recorder fails if it
// does). Its `npc` mark says what Monsters asks of it: its number, tile,
// monster faction, whether it is surely hostile, whether it is a
// hallucination, its power rating and its hit points. It never acts.
void place_npcs( const layout &L )
{
    if( std::ranges::any_of( L.npcs, []( const layout::npc_cell & n ) {
    return !n.faction.empty();
    } ) ) {
        g->faction_manager_ptr->create_if_needed();
    }
    int number = 0;
    for( const auto &n : L.npcs ) {
        ++number;
        const tripoint_bub_ms at = BUB0 + point( n.at.x, n.at.y );
        open_unit( "\"placed_npc\":" + xyz( at ) );
        placing_npcs = true;
        T.observing = true;
        auto guy = make_shared_fast<npc>();
        guy->name = "npc " + std::to_string( number );
        guy->setID( g->assign_npc_id() );
        guy->hallucination = n.hallucination;
        if( !n.faction.empty() ) {
            guy->set_fac( faction_id( n.faction ) );
        }
        if( n.hostile ) {
            ( *guy ).*get( npc_attitude_tag() ) = NPCATT_KILL;
        }
        for( const bodypart_id &bp : guy->get_all_body_parts() ) {
            guy->set_part_hp_max( bp, n.hp );
            guy->set_part_hp_cur( bp, n.hp );
        }
        static_cast<Creature &>( *guy ).setpos( bub_to_abs( at ) );
        get_overmapbuffer( get_avatar().get_dimension() ).insert_npc( guy );
        g->load_npcs();
        if( guy->abs_pos() != bub_to_abs( at ) || g->find_npc( guy->getID() ) != guy.get() ) {
            fail( "npc " + std::to_string( number ) + " was placed at " + xyz( guy->abs_pos() ) +
                  ", not its layout tile " + xyz( at ) );
        }
        npc_numbers[guy.get()] = number;
        placed_npcs.push_back( guy );
        T.observing = false;
        placing_npcs = false;
        draw_recorder::mark( "npc", "\"id\":" + std::to_string( number ) + ",\"at\":" + xyz( at ) +
                             ",\"faction\":" + quote( guy->get_monster_faction().id().str() ) +
                             ",\"guaranteed_hostile\":" + b( guy->guaranteed_hostile() ) +
                             ",\"hallucination\":" + b( guy->is_hallucination() ) +
                             ",\"power\":" + num( guy->power_rating() ) + ",\"hp\":" + std::to_string( n.hp ) );
        draw_recorder::leave_unit();
    }
}

// The layout's NPCs go at the end of a seed, as its monsters do.
void remove_npcs()
{
    for( const auto &guy : placed_npcs ) {
        g->erase_npc( guy->getID() );
        get_overmapbuffer( get_avatar().get_dimension() ).remove_npc( guy->getID() );
    }
    placed_npcs.clear();
    npc_numbers.clear();
}

// ADR 0007's assertion: no Horde is stranded on an overmap it isn't on.
void check_no_stranded_horde()
{
    for( overmap *om : overmaps_near_player() ) {
        for( const auto &entry : groups_of( *om ) ) {
            if( project_to<coords::om>( entry.second.abs_pos.xy() ) != om->pos() ) {
                fail( "a Horde at " + xyz( entry.second.abs_pos ) + " is stranded on overmap " +
                      std::to_string( om->pos().x() ) + "," + std::to_string( om->pos().y() ) +
                      ": not a recordable case" );
            }
        }
    }
}

// The turn's sounds as the monsters hear them (`sounds::process_sounds`):
// one `turn_sound` mark per entry of the map's sound cache, by its index,
// which the `hear` units name.
void note_turn_sounds( map &m )
{
    if( !recording() ) {
        return;
    }
    const auto &sounds = m.m_sound_cache.sound_instances;
    for( size_t i = 0; i < sounds.size(); ++i ) {
        const sound_event &e = sounds[i].sound;
        draw_recorder::mark( "turn_sound", "\"turn\":" + std::to_string( turn_now() ) + ",\"index\":" +
                             std::to_string( i ) + ",\"at\":" + xyz( e.origin ) + ",\"volume\":" +
                             std::to_string( e.volume ) + ",\"category\":" + quote( sound_category_name( e.category ) ) +
                             ",\"description\":" + quote( e.description ) + ",\"id\":" + quote( e.id ) +
                             ",\"movement\":" + b( e.movement_noise ) + ",\"from_player\":" + b( e.from_player ) +
                             ",\"from_monster\":" + b( e.from_monster ) + ",\"monfaction\":" +
                             quote( e.monfaction.str() ) );
    }
}

// Which of the turn's sounds each monster that hears weighs (`heeds`
// marks, after `sounds::process_sounds`): the filtered list BN kept for the
// monster's filter key, by `turn_sound` index, and the monster's tile. The
// key is made as `process_sounds` makes it.
void note_heeded_sounds( map &m )
{
    if( !recording() || m.m_sound_cache.sound_instances.empty() ) {
        return;
    }
    const auto &filtered = m.m_sound_cache.sound_list_filtered;
    for( monster &critter : g->all_monsters() ) {
        if( !critter.can_hear() || critter.is_hallucination() || !m.inbounds( critter.bub_pos() ) ) {
            continue;
        }
        sound_filter_key key;
        key.monfaction = critter.faction.id();
        key.noise_fear = critter.type->has_fear_trigger( mon_trigger::SOUND );
        key.noise_angers = critter.type->has_anger_trigger( mon_trigger::SOUND );
        const bool fears_enemy_sounds = key.noise_fear &&
                                        critter.type->has_fear_trigger( mon_trigger::HOSTILE_CLOSE );
        key.horde_monster = critter.friendly == 0 && !fears_enemy_sounds && key.noise_angers;
        const auto found = filtered.find( key );
        if( found == filtered.end() ) {
            fail( "a monster that hears has no filtered sound list" );
        }
        std::string indices;
        for( const short i : found->second ) {
            indices += std::string( indices.empty() ? "" : "," ) + std::to_string( i );
        }
        draw_recorder::mark( "heeds", "\"turn\":" + std::to_string( turn_now() ) + ",\"at\":" +
                             xyz( critter.abs_pos() ) + ",\"sounds\":[" + indices + "]" );
    }
}

void one_turn( const layout &L, bool record )
{
    map &m = get_map();
    const int t = turn_now();
    if( action_time_scale::once_every_this_tick( 1_days ) ) {
        if( record ) {
            draw_recorder::mark( "daily_step", turn_key() );
        }
        get_overmapbuffer( get_avatar().get_dimension() ).process_mongroups();
    }
    if( action_time_scale::once_every_this_tick( time_duration::from_minutes( 2.5 ) ) ) {
        if( record ) {
            draw_recorder::mark( "move_hordes", turn_key() );
        }
        get_overmapbuffer( get_avatar().get_dimension() ).move_hordes();
        draw_recorder::leave_unit();
        check_no_stranded_horde();
        if( record ) {
            draw_recorder::mark( "spawn_monsters", turn_key() );
        }
        m.spawn_monsters( false );
        draw_recorder::leave_unit();
        if( record ) {
            note_species_of_live_monsters();
        }
    }
    // The player's block of game::do_turn: a `player` move of this turn
    // (BN's game::update_map shifts the bubble: monsters off it are taken
    // back, the submaps coming in spawn), then the layout's sounds of this turn
    // are made as if by the player's action. A loud one (120 dB or more)
    // queues for the batch flood fill as a monster's does; BN would fill it
    // after this turn's monsters move, the recorder fills it now, so the
    // monsters hear it this turn. Then the player hears. (The sounds spread
    // over the map caches, which the player's turn has built in the game.)
    for( const auto &mv : L.moves ) {
        if( mv.turn != t ) {
            continue;
        }
        draw_recorder::leave_unit();
        g->u.setpos( *ORIGIN_ABS + tripoint( mv.x, mv.y, 0 ) );
        g->update_map( g->u );
        draw_recorder::leave_unit();
        BUB0 = abs_to_bub( *ORIGIN_ABS );
        if( record ) {
            write_bubble();
            write_characters();
            note_species_of_live_monsters();
        }
    }
    m.build_map_cache( 0, false );
    for( const auto &s : L.sounds ) {
        if( s.turn != t ) {
            continue;
        }
        sound_event e;
        e.volume = static_cast<short>( s.volume );
        e.origin = BUB0 + tripoint( s.x, s.y, s.z );
        e.category = sound_category( s.category );
        e.description = s.description;
        sounds::sound( e );
    }
    m.batch_flood_fill_sounds();
    m.cull_heard_sounds();
    // The player hearing draws (Characters', not Monsters'): its own unit,
    // which a Monsters replay doesn't serve.
    if( record ) {
        open_unit( turn_key() + ",\"outside\":\"player_hears\"" );
    }
    sounds::process_sound_markers( &get_avatar() );
    draw_recorder::leave_unit();
    // The monsters' block: their vision caches, the turn's sounds, monmove.
    m.build_map_cache( 0, false );
    T.phase = turn_phase::outside;
    T.visits.clear();
    T.last_signal_sound = 0;
    m.cull_heard_sounds();
    note_turn_sounds( m );
    T.in_process_sounds = true;
    sounds::process_sounds();
    T.in_process_sounds = false;
    note_heeded_sounds( m );
    draw_recorder::leave_unit();

    T.phase = turn_phase::before;
    T.snapshot.clear();
    T.lifecycle_current = nullptr;
    T.iterations.clear();
    T.deaths_at.clear();
    T.added = 0;
    T.added_in_lifecycle = 0;
    T.monsters_at_start = 0;
    for( monster &z : g->all_monsters() ) {
        T.monsters_at_start += z.is_dead() ? 0 : 1;
    }
    if( record ) {
        draw_recorder::mark( "monmove", turn_key() );
    }
    ( g.get()->*get( monmove_tag() ) )( monster_activity_ai_mode::normal, nullptr );
    draw_recorder::leave_unit();
    T.phase = turn_phase::outside;
    // As game::do_turn does after monmove: the monsters' own sounds of the
    // turn are flood filled, for the monsters to hear next turn.
    m.cull_heard_sounds();
    m.batch_flood_fill_sounds();
    // ...and the NPCs' block marks every sound heard by NPCs, so that a sound
    // heard by everyone is culled; without it a sound would be heard again
    // every turn.
    sounds::process_sounds_npc();
    draw_recorder::leave_unit();
    calendar::turn += 1_turns;
}

// The seed the player of every case is made from.
constexpr unsigned PLAYER_SEED = 1;

int run_case( const layout &L, const std::vector<unsigned> &seeds, int turns, const std::string &out_dir,
              bool record, const std::string &case_name, const std::string &layout_path )
{
    if( cata::has_hooks( "on_creature_do_turn" ) || cata::has_hooks( "on_monster_do_turn" ) ) {
        fail( "Lua turn-start hooks are registered; the act unit's pre-loop draws aren't keyed" );
    }
    // The ground around the bubble, made once before the seeds' draws, at
    // the layout's clock (the map's light caches follow it).
    calendar::turn = calendar::turn_zero + time_duration::from_turns( L.clock );
    g->u.setpos( tripoint_bub_ms( g_mapsize_x / 2, g_mapsize_y / 2, 0 ) );
    g->update_map( g->u );
    ORIGIN_ABS = g->u.abs_pos();
    lay_out_margin( L );
    for( const unsigned seed : seeds ) {
        if( seed == 0 ) {
            throw std::runtime_error( "seed 0 is ignored by rng_set_engine_seed; use >0" );
        }
        calendar::turn = calendar::turn_zero + time_duration::from_turns( L.clock );
        // Every seed starts with the same fresh player, made from the same
        // draws, not the one the last seed's monsters hurt.
        rng_set_engine_seed( PLAYER_SEED );
        g->u = avatar();
        g->u.create( character_type::NOW );
        action_time_scale::set_calendar_turns_this_tick( 1 );
        get_options().get_option( "WANDER_SPAWNS" ).setValue( L.wander_spawns ? "true" : "false" );
        rng_set_engine_seed( seed );
        lay_out( L );
        species_noted.clear();
        const std::string stem = out_dir + "/seed-" + std::to_string( seed );
        dump_out = std::fopen( ( stem + ".dump.jsonl" ).c_str(), "w" );
        if( record ) {
            draw_recorder::begin( stem + ".case.jsonl",
                                  "\"case\":" + quote( case_name ) + ",\"seed\":" + std::to_string( seed ) +
                                  ",\"turns\":" + std::to_string( turns ) + ",\"layout\":" +
                                  quote( layout_path.substr( layout_path.find_last_of( '/' ) + 1 ) ) +
                                  ",\"start_turn\":" + std::to_string( turn_now() ),
                                  "bn-monsters/10" );
            write_context( L );
        }
        // After the header, so that the placing draws are in the case.
        place_npcs( L );
        place_monsters( L );
        write_observables( 0 );
        rng_set_engine_seed( seed );
        for( int t = 1; t <= turns; ++t ) {
            if( record ) {
                draw_recorder::mark( "turn", "\"turn\":" + std::to_string( turn_now() ) + ",\"n\":" +
                                     std::to_string( t ) );
                write_characters();
                note_species_of_live_monsters();
            }
            const int now = turn_now();
            one_turn( L, record );
            if( record ) {
                draw_recorder::mark( "end_turn", "\"n\":" + std::to_string( t ) );
            }
            write_observables( t );
            // A clock jump: the next turn recorded is the jump's.
            const auto jump = L.clock_jumps.find( now );
            if( jump != L.clock_jumps.end() ) {
                calendar::turn = calendar::turn_zero + time_duration::from_turns( jump->second );
            }
        }
        if( record ) {
            draw_recorder::end();
        }
        std::fclose( dump_out );
        dump_out = nullptr;
        std::printf( "seed %u: %d turns -> %s.dump.jsonl%s\n", seed, turns, stem.c_str(),
                     record ? " (+ case)" : "" );
        g->clear_zombies();
        remove_npcs();
    }
    return debug_has_error_been_observed() ? 2 : 0;
}

std::string arg( std::vector<std::string> &args, const std::string &key, const std::string &def,
                 bool required = false )
{
    for( size_t i = 0; i + 1 < args.size(); ++i ) {
        if( args[i] == key ) {
            std::string v = args[i + 1];
            args.erase( args.begin() + i, args.begin() + i + 2 );
            return v;
        }
    }
    if( required ) {
        throw std::runtime_error( "missing " + key );
    }
    return def;
}

bool flag( std::vector<std::string> &args, const std::string &key )
{
    auto it = std::find( args.begin(), args.end(), key );
    if( it == args.end() ) {
        return false;
    }
    args.erase( it );
    return true;
}

int run( std::vector<std::string> args )
{
    const std::string bn_dir = arg( args, "--bn", "", true );
    const std::string user_dir = arg( args, "--user-dir", "", true );
    const std::string layout_path = arg( args, "--layout", "", true );
    const std::string seeds_s = arg( args, "--seeds", "1" );
    const std::string turns_s = arg( args, "--turns", "" );
    const std::string out_dir = arg( args, "--out-dir", "", true );
    const bool record = flag( args, "--record" );
    const std::string case_name = arg( args, "--case", "monsters" );
    if( !args.empty() ) {
        throw std::runtime_error( "unknown argument " + args.front() );
    }
    std::vector<unsigned> seeds;
    {
        std::stringstream ss( seeds_s );
        std::string s;
        while( std::getline( ss, s, ',' ) ) {
            seeds.push_back( static_cast<unsigned>( std::stoul( s ) ) );
        }
    }
    const layout L = read_layout( layout_path );
    // Setting up draws too (making the overmap, placing): seed the engine
    // first, so that two runs of a case set it up alike.
    rng_set_engine_seed( 1 );
    init_headless( bn_dir, user_dir );
    assure_dir_exist( out_dir );
    const int turns = turns_s.empty() ? L.turns : std::stoi( turns_s );
    return run_case( L, seeds, turns, out_dir, record, case_name, layout_path );
}

void patch_vtables();

} // namespace

// ---- wrapped calls -------------------------------------------------------------
// build.sh links with -Wl,--wrap=<symbol> for each, so every call from another
// object file lands here. `call` / `ret` marks around a foreign call carry
// "port" (the Monsters Port it belongs to) and "fn" (BN's function), with
// its inputs and outputs (CASE_FORMAT.md). Draws made inside sit between.

std::string call_pc( void *ret_addr )
{
    char buf[48];
    std::snprintf( buf, sizeof( buf ), ",\"pc\":\"0x%" PRIxPTR "\"", rel( ret_addr ) );
    return buf;
}
void foreign_call( const char *port, const char *fn, const std::string &inputs, void *ret_addr )
{
    if( recording() ) {
        draw_recorder::mark( "call", std::string( "\"port\":\"" ) + port + "\",\"fn\":\"" + fn + "\"" +
                             ( inputs.empty() ? "" : "," + inputs ) + call_pc( ret_addr ) );
    }
}
void foreign_ret( const char *port, const char *fn, const std::string &outputs )
{
    if( recording() ) {
        draw_recorder::mark( "ret", std::string( "\"port\":\"" ) + port + "\",\"fn\":\"" + fn + "\"" +
                             ( outputs.empty() ? "" : "," + outputs ) );
    }
}

#define RA __builtin_return_address( 0 )

// A monster's gun attack (#42): Combat fires every round of the burst inside
// one `ranged::fire_gun` call, and a round that hits a monster runs that
// monster's own rules there, in the round: the processing of an effect the
// Harm put on it, its death (`check_dead_state`, creature.cpp:1244) and its
// reaction to the hit (`monster::on_hit` from monster.cpp:2632, a call inside
// monster.cpp that --wrap can't see). Each is recorded as a call back into
// Monsters with `"after":"ranged::fire_gun"`: a replay serves its draws to
// Monsters after the whole shot, in the order the rounds landed. What each
// round did to the monster (the damage it dealt, the effects it put on) goes
// on the round's `projectile_attack` ret (`harmed`), as Combat's answer.
struct gun_shot_state {
    // Inside a monster's recorded `ranged::fire_gun`.
    bool firing = false;
    // The monster `monster::deal_projectile_attack` runs for, in a round.
    const monster *target = nullptr;
    // Inside Combat's part of the hit (`Creature::deal_projectile_attack`),
    // outside the monster's own calls.
    bool combat_part = false;
    // The monsters the round hit (a round can go through one into the
    // next), each `[monster, dealt, [[effect, turns, intensity], ...]]`,
    // and the effects put on the one it is hitting.
    std::string harmed;
    std::string effects;
    // The monster's reaction to the hit is being recorded.
    bool on_hit_open = false;
};
gun_shot_state shot;
const char *const after_the_shot = ",\"after\":\"ranged::fire_gun\"";

// Whether a call on `self` is the shot's target's own rule, inside Combat's
// part of a round.
bool targets_shot( const Creature *self )
{
    return shot.firing && shot.combat_part && self != nullptr && self == shot.target;
}

// -- the turn's structure: units ---------------------------------------------------

extern "C" void __real__ZN7monster13process_itemsEv( monster * );
extern "C" void __wrap__ZN7monster13process_itemsEv( monster *self )
{
    if( recording() && T.phase >= turn_phase::before && T.phase <= turn_phase::lifecycle &&
        called_from( RA, "game::monmove" ) ) {
        open_lifecycle( *self );
    }
    __real__ZN7monster13process_itemsEv( self );
}

extern "C" bool __real__ZN21monster_hallucination22needs_lifecycle_expiryERK7monster( const monster & );
extern "C" bool __wrap__ZN21monster_hallucination22needs_lifecycle_expiryERK7monster( const monster &m )
{
    if( recording() && T.phase >= turn_phase::before && T.phase <= turn_phase::lifecycle &&
        called_from( RA, "game::monmove" ) ) {
        open_lifecycle( m );
    }
    return __real__ZN21monster_hallucination22needs_lifecycle_expiryERK7monster( m );
}

extern "C" void __real__ZN7monster3dieEP8Creature( monster *, Creature * );
extern "C" void __wrap__ZN7monster3dieEP8Creature( monster *self, Creature *killer )
{
    if( recording() ) {
        if( called_from( RA, "Creature_tracker::kill_marked_for_death" ) ) {
            // A death unit: (cleanup point, tile it died on, index there).
            const std::string cleanup = T.phase <= turn_phase::before ? "before" : "after";
            const std::string at = xyz( self->abs_pos() );
            const int index = T.deaths_at[cleanup + at]++;
            open_unit( turn_key() + ",\"death\":" + quote( cleanup ) + ",\"at\":" + at + ",\"index\":" +
                       std::to_string( index ) );
        } else if( T.phase >= turn_phase::before && T.phase <= turn_phase::lifecycle &&
                   called_from( RA, "game::monmove" ) ) {
            open_lifecycle( *self );
        }
        // A monster dies once: BN's die() returns at once for a monster
        // already dead (killed in a fight, die() is called again by the
        // attack's later checks and by the cleanup).
        if( !( self->*get( monster_dead_tag() ) ) && targets_shot( self ) ) {
            // Killed by a round of a monster's gun: its death is Monsters' own.
            foreign_call( "Monsters", "monster::die", "\"monster\":" + identity_object( *self ) +
                          after_the_shot, RA );
            event( "death", "\"monster\":" + identity_object( *self ) + ",\"at\":" + xyz( self->abs_pos() ) +
                   ",\"type\":" + quote( self->type->id.str() ) + ",\"killer\":" + creature_ref( killer ) +
                   ",\"hp\":" + std::to_string( self->get_hp() ) );
            shot.combat_part = false;
            __real__ZN7monster3dieEP8Creature( self, killer );
            shot.combat_part = true;
            foreign_ret( "Monsters", "monster::die", "" );
            return;
        }
        if( !( self->*get( monster_dead_tag() ) ) ) {
            event( "death", "\"monster\":" + identity_object( *self ) + ",\"at\":" + xyz( self->abs_pos() ) +
                   ",\"type\":" + quote( self->type->id.str() ) + ",\"killer\":" + creature_ref( killer ) +
                   ",\"hp\":" + std::to_string( self->get_hp() ) );
        }
    }
    __real__ZN7monster3dieEP8Creature( self, killer );
}

extern "C" monster_plan_t __real__ZNK7monster12compute_planERKNS_20compute_plan_contextE( const monster *,
        const monster::compute_plan_context & );
extern "C" monster_plan_t __wrap__ZNK7monster12compute_planERKNS_20compute_plan_contextE( const monster *self,
        const monster::compute_plan_context &ctx )
{
    if( recording() && T.phase >= turn_phase::before && called_from( RA, "game::monmove" ) ) {
        if( T.phase <= turn_phase::lifecycle ) {
            check_budget();
        }
        T.phase = turn_phase::plan;
        open_unit( turn_key() + "," + unit_identity( *self ) + ",\"phase\":\"plan\"" );
        // The Arbitrary order the plan walks (ADR 0007): the factions hostile
        // to each faction, in the hash order of the plan pass's table, and
        // each faction's monsters in snapshot order.
        std::string hostile;
        if( ctx.hostile_fac_map != nullptr ) {
            for( const auto &entry : *ctx.hostile_fac_map ) {
                std::string others;
                for( const auto &other : entry.second ) {
                    others += ( others.empty() ? "" : "," ) + quote( other.id().str() );
                }
                hostile += std::string( hostile.empty() ? "" : "," ) + "[" + quote( entry.first.id().str() ) +
                           ",[" + others + "]]";
            }
        }
        std::string members;
        if( ctx.faction_snap != nullptr ) {
            for( const auto &entry : *ctx.faction_snap ) {
                std::string list;
                for( const monster *m : entry.second ) {
                    list += ( list.empty() ? "" : "," ) + identity_object( *m );
                }
                members += std::string( members.empty() ? "" : "," ) + "[" + quote( entry.first.id().str() ) +
                           ",[" + list + "]]";
            }
        }
        draw_recorder::mark( "order", "\"what\":\"plan_factions\",\"hostile\":[" + hostile + "],\"members\":[" +
                             members + "]" );
    }
    return __real__ZNK7monster12compute_planERKNS_20compute_plan_contextE( self, ctx );
}

void open_act( const monster &m, const char *how )
{
    if( T.phase <= turn_phase::lifecycle ) {
        check_budget();
    }
    T.phase = turn_phase::act;
    const int iteration = T.iterations[&m]++;
    open_unit( turn_key() + "," + unit_identity( m ) + ",\"phase\":\"act\",\"iteration\":" + std::to_string( iteration ) +
               ",\"how\":" + quote( how ) );
}

extern "C" void __real__ZN7monster10apply_planERK14monster_plan_t( monster *, const monster_plan_t & );
extern "C" void __wrap__ZN7monster10apply_planERK14monster_plan_t( monster *self, const monster_plan_t &plan )
{
    if( recording() && T.phase >= turn_phase::before && called_from( RA, "game::monmove" ) ) {
        open_act( *self, "apply_plan" );
    }
    __real__ZN7monster10apply_planERK14monster_plan_t( self, plan );
}

extern "C" void __real__ZN7monster4planEv( monster * );
extern "C" void __wrap__ZN7monster4planEv( monster *self )
{
    if( recording() && T.phase >= turn_phase::before && called_from( RA, "game::monmove" ) ) {
        open_act( *self, "plan" );
        // A plan from live state walks the live faction map (ADR 0007).
        std::string factions;
        for( const auto &entry : g->critter_tracker->factions() ) {
            std::string list;
            for( const auto &weak : entry.second ) {
                if( const auto shared = weak.lock() ) {
                    list += ( list.empty() ? "" : "," ) + identity_object( *shared );
                }
            }
            factions += std::string( factions.empty() ? "" : "," ) + "[" + quote( entry.first.id().str() ) +
                        ",[" + list + "]]";
        }
        draw_recorder::mark( "order", "\"what\":\"live_factions\",\"factions\":[" + factions + "]" );
    }
    __real__ZN7monster4planEv( self );
}

extern "C" void __real__ZN7monster4moveEv( monster * );
extern "C" void __wrap__ZN7monster4moveEv( monster *self )
{
    if( recording() && T.phase >= turn_phase::before && called_from( RA, "game::monmove" ) ) {
        open_act( *self, "move" );
    }
    __real__ZN7monster4moveEv( self );
}

extern "C" void __real__ZN7monster10hear_soundERK11sound_eventssbb( monster *, const sound_event &, short, short,
        bool, bool );
extern "C" void __wrap__ZN7monster10hear_soundERK11sound_eventssbb( monster *self, const sound_event &source,
        short heard_vol, short ambient, bool reinforce, bool afraid )
{
    if( recording() && T.in_process_sounds ) {
        const auto &sounds = get_map().m_sound_cache.sound_instances;
        int index = -1;
        for( size_t i = 0; i < sounds.size(); ++i ) {
            if( &sounds[i].sound == &source ) {
                index = static_cast<int>( i );
            }
        }
        if( index < 0 ) {
            fail( "a monster heard a sound that isn't in the turn's sounds" );
        }
        open_unit( turn_key() + "," + unit_identity( *self ) + ",\"phase\":\"hear\",\"sound\":" + std::to_string( index ) );
        draw_recorder::mark( "hears", "\"at\":" + xyz( self->abs_pos() ) + ",\"heard_vol\":" +
                             std::to_string( heard_vol ) + ",\"ambient\":" +
                             std::to_string( ambient ) + ",\"reinforce\":" + b( reinforce ) + ",\"afraid\":" +
                             b( afraid ) );
    }
    __real__ZN7monster10hear_soundERK11sound_eventssbb( self, source, heard_vol, ambient, reinforce, afraid );
    if( recording() && T.in_process_sounds ) {
        draw_recorder::leave_unit();
    }
}

extern "C" bool __real__ZN16Creature_tracker3addERKSt12__shared_ptrI7monsterLN9__gnu_cxx12_Lock_policyE0EE(
    Creature_tracker *, const shared_ptr_fast<monster> & );
extern "C" bool __wrap__ZN16Creature_tracker3addERKSt12__shared_ptrI7monsterLN9__gnu_cxx12_Lock_policyE0EE(
    Creature_tracker *self, const shared_ptr_fast<monster> &critter )
{
    const bool added = __real__ZN16Creature_tracker3addERKSt12__shared_ptrI7monsterLN9__gnu_cxx12_Lock_policyE0EE(
                           self, critter );
    if( added && recording() && critter ) {
        ++T.added;
        if( T.phase == turn_phase::lifecycle ) {
            ++T.added_in_lifecycle;
        }
        event( "spawned", "\"at\":" + xyz( critter->abs_pos() ) + ",\"type\":" + quote( critter->type->id.str() ) );
    }
    return added;
}

extern "C" void __real__ZN13overmapbuffer15despawn_monsterERK7monster( overmapbuffer *, const monster & );
extern "C" void __wrap__ZN13overmapbuffer15despawn_monsterERK7monster( overmapbuffer *self, const monster &m )
{
    if( recording() ) {
        draw_recorder::leave_unit();
        event( "take_back", "\"monster\":" + identity_object( m ) + ",\"at\":" + xyz( m.abs_pos() ) + ",\"type\":" +
               quote( m.type->id.str() ) );
    }
    __real__ZN13overmapbuffer15despawn_monsterERK7monster( self, m );
}

extern "C" void __real__ZN7overmap11move_hordesEv( overmap * );
extern "C" void __wrap__ZN7overmap11move_hordesEv( overmap *self )
{
    if( !recording() ) {
        __real__ZN7overmap11move_hordesEv( self );
        return;
    }
    H = horde_pass();
    H.active = true;
    const auto indices = indices_at_positions( *self );
    for( auto &entry : groups_of( *self ) ) {
        const mongroup &mg = entry.second;
        if( !mg.horde || mg.horde_behaviour == "nemesis" ) {
            continue;
        }
        H.visits.push_back( { horde_key( *self, entry.first, indices.at( &mg ), "\"move\"" ), self, entry.first } );
    }
    // Monsters joining a Horde join in the hash order of the despawned
    // monsters (an Arbitrary order, ADR 0007), in the overmap's join unit:
    // it opens when the first of them is asked whether it will join, or
    // after the moves when none is.
    std::string joining;
    for( const auto &entry : despawned_of( *self ) ) {
        joining += std::string( joining.empty() ? "" : "," ) + "{\"submap\":[" + std::to_string( entry.first.x() ) +
                   "," + std::to_string( entry.first.y() ) + "," + std::to_string( entry.first.z() ) + "],\"type\":" +
                   quote( entry.second.type->id.str() ) + ",\"at\":" + xyz( entry.second.abs_pos() ) + ",\"outside\":" +
                   b( get_map().is_outside( entry.second.bub_pos() ) ) + "}";
    }
    const std::string overmap_pos = "[" + std::to_string( self->pos().x() ) + "," + std::to_string(
                                        self->pos().y() ) + "]";
    if( !joining.empty() && get_option<bool>( "WANDER_SPAWNS" ) ) {
        H.join_key = turn_key() + ",\"horde\":\"join\",\"overmap\":" + overmap_pos;
        H.joining_order = "\"what\":\"joining\",\"overmap\":" + overmap_pos + ",\"monsters\":[" + joining + "]";
    }
    __real__ZN7overmap11move_hordesEv( self );
    if( !H.join_key.empty() && !H.joining ) {
        open_join_unit();
    }
    draw_recorder::leave_unit();
    if( H.next != H.visits.size() ) {
        fail( "a Horde move pass visited " + std::to_string( H.visits.size() ) + " Hordes but " +
              std::to_string( H.next ) + " drew" );
    }
    H = horde_pass();
}

extern "C" void __real__ZN7overmap13signal_hordesERKN6coords11coord_pointI8tripointLNS0_6originE1ELNS0_5scaleE2EEEi(
    overmap *, const tripoint_abs_sm &, int );
extern "C" void __wrap__ZN7overmap13signal_hordesERKN6coords11coord_pointI8tripointLNS0_6originE1ELNS0_5scaleE2EEEi(
    overmap *self, const tripoint_abs_sm &p, int sig_power )
{
    if( !recording() ) {
        __real__ZN7overmap13signal_hordesERKN6coords11coord_pointI8tripointLNS0_6originE1ELNS0_5scaleE2EEEi( self, p,
                sig_power );
        return;
    }
    std::string source = "\"other\"";
    if( T.in_process_sounds ) {
        // The loud sound signalling: the first of the turn's sounds from here
        // on whose origin lies in the signalled submap.
        const auto &sounds = get_map().m_sound_cache.sound_instances;
        int index = -1;
        for( size_t i = T.last_signal_sound; i < sounds.size(); ++i ) {
            if( project_to<coords::sm>( bub_to_abs( sounds[i].sound.origin ) ) == p ) {
                index = static_cast<int>( i );
                break;
            }
        }
        if( index < 0 ) {
            fail( "a Horde signal doesn't come from one of the turn's sounds" );
        }
        T.last_signal_sound = index;
        source = std::to_string( index );
    }
    H = horde_pass();
    H.active = true;
    H.signal = true;
    const auto indices = indices_at_positions( *self );
    for( auto &entry : groups_of( *self ) ) {
        const mongroup &mg = entry.second;
        if( !mg.horde || mg.horde_behaviour == "nemesis" || sig_power < rl_dist( p, mg.abs_pos ) ) {
            continue;
        }
        H.visits.push_back( { horde_key( *self, entry.first, indices.at( &mg ), "\"signal\",\"sound\":" + source ),
                              self, entry.first } );
    }
    draw_recorder::mark( "signal", "\"at\":" + xyz( p ) + ",\"power\":" + std::to_string( sig_power ) + ",\"sound\":" +
                         source );
    __real__ZN7overmap13signal_hordesERKN6coords11coord_pointI8tripointLNS0_6originE1ELNS0_5scaleE2EEEi( self, p,
            sig_power );
    draw_recorder::leave_unit();
    if( H.next != H.visits.size() ) {
        fail( "a Horde signal visited " + std::to_string( H.visits.size() ) + " Hordes but " +
              std::to_string( H.next ) + " drew" );
    }
    H = horde_pass();
}

// ADR 0007's assertion: cases spawn only into the main map.
extern "C" void __real__ZN3map14spawn_monstersEb( map *, bool );
extern "C" void __wrap__ZN3map14spawn_monstersEb( map *self, bool ignore_sight )
{
    if( recording() ) {
        if( self != &get_map() ) {
            fail( "monsters spawn into a map that isn't the main map: not a recordable case" );
        }
    }
    __real__ZN3map14spawn_monstersEb( self, ignore_sight );
}

// The first monster taken back asked whether it will join a Horde starts
// the overmap's join unit: its attraction to Hordes is drawn there.
extern "C" bool __real__ZN7monster15will_join_hordeEi( monster *, int );
extern "C" bool __wrap__ZN7monster15will_join_hordeEi( monster *self, int size )
{
    if( recording() && H.active && !H.signal && !H.join_key.empty() && !H.joining ) {
        open_join_unit();
    }
    return __real__ZN7monster15will_join_hordeEi( self, size );
}

// map::spawn_monsters_submap starts by loading the monsters taken back out
// of the submap (overmapbuffer::spawn_monster, called across object files,
// unlike the submap's own function): one spawn unit per submap, opened here
// when anything comes in: monsters taken back, a group holding monsters, or
// the submap's spawn points (a litter, #45), as Rust's `Monsters::spawn_into_submap`
// begins it. In it: the submap's
// `submap` mark (whether it is uniform), the `loading` order of the
// monsters taken back, and, where BN checks the player's sight (not on the
// bubble's edge, on the player's level), the `spawn_sight` mark: the range
// and every tile of the submap the player sees within it.
extern "C" void __real__ZN13overmapbuffer13spawn_monsterERKN6coords11coord_pointI8tripointLNS0_6originE1ELNS0_5scaleE2EEE(
    overmapbuffer *, const tripoint_abs_sm & );
extern "C" void __wrap__ZN13overmapbuffer13spawn_monsterERKN6coords11coord_pointI8tripointLNS0_6originE1ELNS0_5scaleE2EEE(
    overmapbuffer *self, const tripoint_abs_sm &p )
{
    if( recording() ) {
        draw_recorder::leave_unit();
        point_om_sm sm;
        point_abs_om omp;
        std::tie( omp, sm ) = project_remain<coords::om>( p.xy() );
        auto &taken_back = despawned_of( self->get( omp ) );
        const auto bucket = taken_back.equal_range( tripoint_om_sm( sm, p.z() ) );
        std::string loading;
        for( auto it = bucket.first; it != bucket.second; ++it ) {
            loading += std::string( loading.empty() ? "" : "," ) + xyz( it->second.abs_pos() );
        }
        map &m = get_map();
        const submap *spawning = m.get_mapbuffer().lookup_submap_in_memory( p );
        const bool spawn_points = spawning != nullptr && !spawning->spawns.empty();
        if( !loading.empty() || !self->groups_at( p ).empty() || spawn_points ) {
            draw_recorder::enter_unit( turn_key() + ",\"spawn\":\"submap\",\"submap\":" + xyz( p ) );
            const submap *current = m.get_mapbuffer().lookup_submap_in_memory( p );
            const point_abs_sm sub = m.get_abs_sub();
            const tripoint_bub_sm gp( p.x() - sub.x(), p.y() - sub.y(), p.z() );
            std::string indoors;
            for( const point_sm_ms sm_ms : submap_tiles() ) {
                const tripoint_bub_ms fp = project_combine( gp, sm_ms );
                if( !m.is_outside( fp ) ) {
                    indoors += std::string( indoors.empty() ? "" : "," ) + xyz( fp );
                }
            }
            draw_recorder::mark( "submap", "\"at\":" + xyz( p ) + ",\"uniform\":" +
                                 b( current != nullptr && current->is_uniform ) + ",\"indoors\":[" + indoors + "]" );
            if( !loading.empty() ) {
                draw_recorder::mark( "order", "\"what\":\"loading\",\"submap\":" + xyz( p ) + ",\"monsters\":[" +
                                     loading + "]" );
            }
            const int size = m.getmapsize();
            const bool edge = gp.x() == 0 || gp.y() == 0 || gp.x() + 1 == size || gp.y() + 1 == size;
            if( !edge && gp.z() == g->u.bub_pos().z() ) {
                T.observing = true;
                const int s_range = std::min( g_half_mapsize_x, g->u.sight_range( g->light_level( g->u.bub_pos().z() ) ) );
                std::string seen;
                for( const point_sm_ms sm_ms : submap_tiles() ) {
                    const tripoint_bub_ms fp = project_combine( gp, sm_ms );
                    if( m.sees( g->u.bub_pos(), fp, s_range ) ) {
                        seen += std::string( seen.empty() ? "" : "," ) + xyz( fp );
                    }
                }
                T.observing = false;
                draw_recorder::mark( "spawn_sight", "\"at\":" + xyz( p ) + ",\"range\":" + std::to_string( s_range ) +
                                     ",\"seen\":[" + seen + "]" );
            }
        }
    }
    __real__ZN13overmapbuffer13spawn_monsterERKN6coords11coord_pointI8tripointLNS0_6originE1ELNS0_5scaleE2EEE( self, p );
}

// -- Observables: messages and sounds -----------------------------------------------

extern "C" void __real__Z7add_msgNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE( std::string );
extern "C" void __wrap__Z7add_msgNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE( std::string msg )
{
    event( "message", "\"text\":" + quote( msg ) + call_pc( RA ) );
    __real__Z7add_msgNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE( std::move( msg ) );
}
extern "C" void __real__Z7add_msgRK19game_message_paramsNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE(
    const game_message_params &, std::string );
extern "C" void __wrap__Z7add_msgRK19game_message_paramsNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE(
    const game_message_params &params, std::string msg )
{
    event( "message", "\"type\":" + std::to_string( static_cast<int>( params.type ) ) + ",\"text\":" + quote( msg ) +
           call_pc( RA ) );
    __real__Z7add_msgRK19game_message_paramsNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEE( params,
            std::move( msg ) );
}

extern "C" void __real__ZN6sounds5soundERK11sound_event( const sound_event & );
extern "C" void __wrap__ZN6sounds5soundERK11sound_event( const sound_event &e )
{
    event( "sound", "\"at\":" + xyz( e.origin ) + ",\"volume\":" + std::to_string( e.volume ) + ",\"category\":" +
           quote( sound_category_name( e.category ) ) + ",\"description\":" + quote( e.description ) +
           ",\"id\":" + quote( e.id ) + ",\"from_monster\":" + b( e.from_monster ) + ",\"movement\":" +
           b( e.movement_noise ) + call_pc( RA ) );
    __real__ZN6sounds5soundERK11sound_event( e );
}

// -- Ports: Reality bubble -------------------------------------------------------------

extern "C" bash_results __real__ZN3map4bashERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEibbbPK7vehicle(
    map *, const tripoint_bub_ms &, int, bool, bool, bool, const vehicle * );
extern "C" bash_results __wrap__ZN3map4bashERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEibbbPK7vehicle(
    map *self, const tripoint_bub_ms &p, int str, bool silent, bool destroy, bool bash_floor, const vehicle *veh )
{
    foreign_call( "RealityBubble", "map::bash", "\"at\":" + xyz( p ) + ",\"strength\":" + std::to_string( str ) +
                  ",\"silent\":" + b( silent ) + ",\"destroy\":" + b( destroy ), RA );
    const bash_results r =
        __real__ZN3map4bashERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEibbbPK7vehicle( self, p, str,
                silent, destroy, bash_floor, veh );
    foreign_ret( "RealityBubble", "map::bash", "\"did_bash\":" + b( r.did_bash ) + ",\"success\":" +
                 b( r.success ) + ",\"ter\":" + quote( self->ter( p ).id().str() ) + ",\"furn\":" +
                 quote( self->furn( p ).id().str() ) );
    return r;
}

extern "C" bool __real__ZN3map9open_doorERKSt7variantIJP7monsterP9CharacterEERKN6coords11coord_pointI8tripointLNS8_6originE2ELNS8_5scaleE0EEEb(
    map *, const map::interacting_entity &, const tripoint_bub_ms &, bool );
extern "C" bool __wrap__ZN3map9open_doorERKSt7variantIJP7monsterP9CharacterEERKN6coords11coord_pointI8tripointLNS8_6originE2ELNS8_5scaleE0EEEb(
    map *self, const map::interacting_entity &who, const tripoint_bub_ms &p, bool inside )
{
    foreign_call( "RealityBubble", "map::open_door", "\"at\":" + xyz( p ) + ",\"inside\":" + b( inside ), RA );
    const bool r =
        __real__ZN3map9open_doorERKSt7variantIJP7monsterP9CharacterEERKN6coords11coord_pointI8tripointLNS8_6originE2ELNS8_5scaleE0EEEb(
            self, who, p, inside );
    foreign_ret( "RealityBubble", "map::open_door", "\"r\":" + b( r ) + ",\"ter\":" +
                 quote( self->ter( p ).id().str() ) + ",\"furn\":" + quote( self->furn( p ).id().str() ) );
    return r;
}

// A trap springing on a creature (#40): `trap::trigger`, which
// mapbuffer::creature_on_trap calls once the creature didn't avoid it
// (that avoidance is Monsters' rule, and its draws Monsters' own). Inside
// it, an effect the trap puts on a monster is Monsters' own (recorded as a
// call back into Monsters, `add_effect` below), and the Harm it deals lands
// through Combat (`Creature::deal_damage`). The `ret`: the trap left on the
// tile (a bear trap is taken off), where the creature stands, its moves
// (a spiked board takes 80) and hit points.
int in_trap = 0;
// What the trap now springing did to its creature, for its `ret`: the
// effects its own code put on it, `[id, turns, intensity]`, and each Harm it
// dealt it (`Creature::deal_damage`), in order.
const Creature *trap_victim = nullptr;
std::string trap_effects;
std::string trap_harms;
extern "C" void __real__ZNK4trap7triggerERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEP8CreatureP4item(
    const trap *, const tripoint_bub_ms &, Creature *, item * );
extern "C" void __wrap__ZNK4trap7triggerERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEP8CreatureP4item(
    const trap *self, const tripoint_bub_ms &pos, Creature *c, item *it )
{
    const bool on_creature = c != nullptr;
    if( on_creature ) {
        foreign_call( "RealityBubble", "trap::trigger", "\"at\":" + xyz( pos ) + ",\"creature\":" + creature_ref( c ) +
                      ",\"trap\":" + quote( self->id.str() ) + ",\"moves\":" + std::to_string( c->moves ) +
                      ",\"hp\":" + std::to_string( c->get_hp() ), RA );
        ++in_trap;
        trap_victim = c;
        trap_effects.clear();
        trap_harms.clear();
    }
    __real__ZNK4trap7triggerERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEP8CreatureP4item( self, pos,
            c, it );
    if( on_creature ) {
        --in_trap;
        trap_victim = nullptr;
        foreign_ret( "RealityBubble", "trap::trigger", "\"trap_left\":" + quote( get_map().tr_at( pos ).id.str() ) +
                     ",\"moved_to\":" + xyz( c->bub_pos() ) + ",\"moves\":" + std::to_string( c->moves ) + ",\"hp\":" +
                     std::to_string( c->get_hp() ) + ",\"dead\":" + b( c->is_dead_state() ) + ",\"effects\":[" +
                     trap_effects + "],\"harms\":[" + trap_harms + "]" );
    }
}

// The Reality bubble's reads a monster makes of the map (#40): a single
// `call` mark with the answer `r`, as `map::sees` is, when a monster's own
// code asks (not the pathfinder's).
void map_read( const char *fn, const std::string &inputs, const std::string &r, void *ret_addr )
{
    if( recording() && called_from( ret_addr, "monster::" ) ) {
        draw_recorder::mark( "call", std::string( "\"port\":\"RealityBubble\",\"fn\":\"" ) + fn + "\"," + inputs +
                             ",\"r\":" + r + call_pc( ret_addr ) );
    }
}

extern "C" bool __real__ZNK3map11is_bashableERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEb(
    const map *, const tripoint_bub_ms &, bool );
extern "C" bool __wrap__ZNK3map11is_bashableERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEb(
    const map *self, const tripoint_bub_ms &p, bool allow_floor )
{
    const bool r = __real__ZNK3map11is_bashableERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEb( self,
                   p, allow_floor );
    map_read( "map::is_bashable", "\"at\":" + xyz( p ) + ",\"allow_floor\":" + b( allow_floor ), b( r ), RA );
    return r;
}

extern "C" bool __real__ZNK3map15is_bashable_terERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEb(
    const map *, const tripoint_bub_ms &, bool );
extern "C" bool __wrap__ZNK3map15is_bashable_terERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEb(
    const map *self, const tripoint_bub_ms &p, bool allow_floor )
{
    const bool r = __real__ZNK3map15is_bashable_terERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEb(
                       self, p, allow_floor );
    map_read( "map::is_bashable_ter", "\"at\":" + xyz( p ) + ",\"allow_floor\":" + b( allow_floor ), b( r ), RA );
    return r;
}

extern "C" int __real__ZNK3map11bash_ratingEiRKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEb(
    const map *, int, const tripoint_bub_ms &, bool );
extern "C" int __wrap__ZNK3map11bash_ratingEiRKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEb(
    const map *self, int str, const tripoint_bub_ms &p, bool allow_floor )
{
    const int r = __real__ZNK3map11bash_ratingEiRKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEb( self,
                  str, p, allow_floor );
    map_read( "map::bash_rating", "\"at\":" + xyz( p ) + ",\"strength\":" + std::to_string( str ) +
              ",\"allow_floor\":" + b( allow_floor ), std::to_string( r ), RA );
    return r;
}

extern "C" int __real__ZNK3map16climb_difficultyERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEE(
    const map *, const tripoint_bub_ms & );
extern "C" int __wrap__ZNK3map16climb_difficultyERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEE(
    const map *self, const tripoint_bub_ms &p )
{
    const int r = __real__ZNK3map16climb_difficultyERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEE( self,
                  p );
    map_read( "map::climb_difficulty", "\"at\":" + xyz( p ), std::to_string( r ), RA );
    return r;
}

// `who` is a std::variant<const monster *, const Character *>, passed by
// reference: only passed through.
extern "C" bool __real__ZNK3map13can_open_doorERKSt7variantIJPK7monsterPK9CharacterEERKN6coords11coord_pointI8tripointLNSA_6originE2ELNSA_5scaleE0EEEb(
    const map *, const void *, const tripoint_bub_ms &, bool );
extern "C" bool __wrap__ZNK3map13can_open_doorERKSt7variantIJPK7monsterPK9CharacterEERKN6coords11coord_pointI8tripointLNSA_6originE2ELNSA_5scaleE0EEEb(
    const map *self, const void *who, const tripoint_bub_ms &p, bool inside )
{
    const bool r =
        __real__ZNK3map13can_open_doorERKSt7variantIJPK7monsterPK9CharacterEERKN6coords11coord_pointI8tripointLNSA_6originE2ELNSA_5scaleE0EEEb(
            self, who, p, inside );
    map_read( "map::can_open_door", "\"at\":" + xyz( p ) + ",\"inside\":" + b( inside ), b( r ), RA );
    return r;
}

// -- Ports: Perception and Light ------------------------------------------------------

extern "C" bool __real__ZNK3map4seesERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES7_i(
    const map *, const tripoint_bub_ms &, const tripoint_bub_ms &, int );
extern "C" bool __wrap__ZNK3map4seesERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES7_i(
    const map *self, const tripoint_bub_ms &from, const tripoint_bub_ms &to, int range )
{
    const bool r = __real__ZNK3map4seesERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES7_i( self, from,
                   to, range );
    if( recording() ) {
        draw_recorder::mark( "call", "\"port\":\"Perception\",\"fn\":\"map::sees\",\"from\":" + xyz( from ) + ",\"to\":" +
                             xyz( to ) + ",\"range\":" + std::to_string( range ) + ",\"r\":" + b( r ) + call_pc( RA ) );
    }
    return r;
}

extern "C" bool __real__ZNK3map4seesERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES7_iRi(
    const map *, const tripoint_bub_ms &, const tripoint_bub_ms &, int, int & );
extern "C" bool __wrap__ZNK3map4seesERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES7_iRi(
    const map *self, const tripoint_bub_ms &from, const tripoint_bub_ms &to, int range, int &slope )
{
    const bool r = __real__ZNK3map4seesERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES7_iRi( self,
                   from, to, range, slope );
    if( recording() ) {
        draw_recorder::mark( "call", "\"port\":\"Perception\",\"fn\":\"map::sees\",\"from\":" + xyz( from ) + ",\"to\":" +
                             xyz( to ) + ",\"range\":" + std::to_string( range ) + ",\"r\":" + b( r ) + ",\"slope\":" +
                             std::to_string( slope ) + call_pc( RA ) );
    }
    return r;
}

extern "C" int __real__ZNK9scent_map3getERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEE(
    const scent_map *, const tripoint_bub_ms & );
extern "C" int __wrap__ZNK9scent_map3getERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEE(
    const scent_map *self, const tripoint_bub_ms &p )
{
    const int r = __real__ZNK9scent_map3getERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEE( self, p );
    if( recording() ) {
        draw_recorder::mark( "call", "\"port\":\"Perception\",\"fn\":\"scent_map::get\",\"at\":" + xyz( p ) + ",\"r\":" +
                             std::to_string( r ) + call_pc( RA ) );
    }
    return r;
}

extern "C" float __real__ZNK3map16ambient_light_atERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEESt15source_location(
    const map *, const tripoint_bub_ms &, std::source_location );
extern "C" float __wrap__ZNK3map16ambient_light_atERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEESt15source_location(
    const map *self, const tripoint_bub_ms &p, std::source_location loc )
{
    const float r =
        __real__ZNK3map16ambient_light_atERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEESt15source_location(
            self, p, loc );
    if( recording() ) {
        draw_recorder::mark( "call", "\"port\":\"Light\",\"fn\":\"map::ambient_light_at\",\"at\":" + xyz( p ) + ",\"r\":" +
                             num( r ) + call_pc( RA ) );
    }
    return r;
}

// -- Ports: Fields ----------------------------------------------------------------

extern "C" void __real__ZN3map17creature_in_fieldER8Creature( map *, Creature & );
extern "C" void __wrap__ZN3map17creature_in_fieldER8Creature( map *self, Creature &c )
{
    if( recording() && T.phase >= turn_phase::before && T.phase <= turn_phase::lifecycle &&
        called_from( RA, "game::monmove" ) ) {
        if( const monster *m = dynamic_cast<const monster *>( &c ) ) {
            open_lifecycle( *m );
        }
    }
    foreign_call( "Fields", "map::creature_in_field", "\"creature\":" + creature_ref( &c ) + ",\"hp\":" +
                  std::to_string( c.get_hp() ), RA );
    __real__ZN3map17creature_in_fieldER8Creature( self, c );
    foreign_ret( "Fields", "map::creature_in_field", "\"at\":" + xyz( c.bub_pos() ) + ",\"hp\":" +
                 std::to_string( c.get_hp() ) + ",\"dead\":" + b( c.is_dead_state() ) );
}

extern "C" void __real__ZN3map10emit_fieldERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEERK9string_idI4emitEf(
    map *, const tripoint_bub_ms &, const emit_id &, float );
extern "C" void __wrap__ZN3map10emit_fieldERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEERK9string_idI4emitEf(
    map *self, const tripoint_bub_ms &p, const emit_id &src, float mul )
{
    foreign_call( "Fields", "map::emit_field", "\"at\":" + xyz( p ) + ",\"emit\":" + quote( src.str() ) + ",\"mul\":" +
                  num( mul ), RA );
    __real__ZN3map10emit_fieldERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEERK9string_idI4emitEf(
        self, p, src, mul );
    foreign_ret( "Fields", "map::emit_field", "" );
}

// -- Ports: Items -------------------------------------------------------------------

// Whether any frame of the call (inlined ones included) is in `function`.
bool called_within( void *ret_addr, const char *function_prefix )
{
    for( const frame &f : where->frames( rel( ret_addr ) ) ) {
        if( f.function.rfind( function_prefix, 0 ) == 0 ) {
            return true;
        }
    }
    return false;
}

// A clutch of eggs (monster::reproduce): Items' call. And a dying monster's
// inventory dropped on its tile (monster::die, such as the bear trap it
// died in, #40): Items' call too, which Items answers without the dice, so a
// single mark (`by`, the item, and `r`, whether it stayed off the map). Only
// those callers': death drops and mapgen add items through it too, and are
// not this Port's call.
extern "C" detached_ptr<item>
__real__ZN3map19add_item_or_chargesERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEO12detached_ptrI4itemEb(
    map *, const tripoint_bub_ms &, detached_ptr<item> &&, bool );
extern "C" detached_ptr<item>
__wrap__ZN3map19add_item_or_chargesERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEO12detached_ptrI4itemEb(
    map *self, const tripoint_bub_ms &pos, detached_ptr<item> &&obj, bool overflow )
{
    const bool clutch = recording() && obj && called_within( RA, "monster::reproduce" );
    const bool dropped = recording() && obj && called_within( RA, "monster::die" );
    const std::string dropped_item = dropped ? obj->typeId().str() : std::string();
    if( clutch ) {
        foreign_call( "Items", "map::add_item_or_charges", "\"at\":" + xyz( pos ) + ",\"item\":" +
                      quote( obj->typeId().str() ) + ",\"charges\":" + std::to_string( obj->charges ) +
                      ",\"birthday\":" + std::to_string( to_turns<int>( obj->birthday() - calendar::turn_zero ) ) +
                      ",\"friendly\":" + b( obj->has_flag( flag_SPAWN_FRIENDLY ) ) + ",\"overflow\":" + b( overflow ),
                      RA );
    }
    detached_ptr<item> r =
        __real__ZN3map19add_item_or_chargesERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEEO12detached_ptrI4itemEb(
            self, pos, std::move( obj ), overflow );
    if( clutch ) {
        foreign_ret( "Items", "map::add_item_or_charges", "\"left\":" + b( static_cast<bool>( r ) ) );
    }
    if( dropped ) {
        draw_recorder::mark( "call", "\"port\":\"Items\",\"fn\":\"map::add_item_or_charges\",\"by\":\"monster::die\",\"at\":" +
                             xyz( pos ) + ",\"item\":" + quote( dropped_item ) + ",\"r\":" + b( static_cast<bool>( r ) ) +
                             call_pc( RA ) );
    }
    return r;
}

extern "C" detached_ptr<item> __real__ZN4item11make_corpseERK9string_idI5mtypeE10time_pointRKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEEi(
    const mtype_id &, time_point, const std::string &, int );
extern "C" detached_ptr<item> __wrap__ZN4item11make_corpseERK9string_idI5mtypeE10time_pointRKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEEi(
    const mtype_id &mt, time_point turn, const std::string &name, int upgrade_time )
{
    foreign_call( "Items", "item::make_corpse", "\"type\":" + quote( mt.str() ) + ",\"died\":" +
                  std::to_string( to_turns<int>( turn - calendar::turn_zero ) ) + ",\"name\":" + quote( name ) +
                  ",\"upgrade_time\":" + std::to_string( upgrade_time ), RA );
    detached_ptr<item> r =
        __real__ZN4item11make_corpseERK9string_idI5mtypeE10time_pointRKNSt7__cxx1112basic_stringIcSt11char_traitsIcESaIcEEEi(
            mt, turn, name, upgrade_time );
    foreign_ret( "Items", "item::make_corpse", "\"item\":" + quote( r ? r->typeId().str() : "" ) );
    return r;
}

std::string item_list( const std::vector<detached_ptr<item>> &items )
{
    std::string out;
    for( const auto &it : items ) {
        out += ( out.empty() ? "" : "," ) + quote( it ? it->typeId().str() : "" );
    }
    return "[" + out + "]";
}

extern "C" std::vector<detached_ptr<item>> __real__ZN10item_group10items_fromERK9string_idI10Item_groupERK10time_point(
    const item_group_id &, const time_point & );
extern "C" std::vector<detached_ptr<item>> __wrap__ZN10item_group10items_fromERK9string_idI10Item_groupERK10time_point(
    const item_group_id &group, const time_point &birthday )
{
    foreign_call( "Items", "item_group::items_from", "\"group\":" + quote( group.str() ), RA );
    std::vector<detached_ptr<item>> r =
        __real__ZN10item_group10items_fromERK9string_idI10Item_groupERK10time_point( group, birthday );
    foreign_ret( "Items", "item_group::items_from", "\"items\":" + item_list( r ) );
    return r;
}

extern "C" std::vector<detached_ptr<item>> __real__ZN10item_group10items_fromERK9string_idI10Item_groupE(
    const item_group_id & );
extern "C" std::vector<detached_ptr<item>> __wrap__ZN10item_group10items_fromERK9string_idI10Item_groupE(
    const item_group_id &group )
{
    foreign_call( "Items", "item_group::items_from", "\"group\":" + quote( group.str() ), RA );
    std::vector<detached_ptr<item>> r = __real__ZN10item_group10items_fromERK9string_idI10Item_groupE( group );
    foreign_ret( "Items", "item_group::items_from", "\"items\":" + item_list( r ) );
    return r;
}

// An item left on a tile during the monsters' turn (#40): the bear trap or
// the snare's parts a monster breaks free of (`monster::move_effects`) or
// dies in (`monster::die`). BN calls it through the out-of-line overload
// taking a string, so the caller can't be told by its return address.
extern "C" void
__real__ZN3map10spawn_itemERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEERK9string_idI5itypeEjiRK10time_pointi(
    map *, const tripoint_bub_ms &, const itype_id &, unsigned, int, const time_point &, int );
extern "C" void
__wrap__ZN3map10spawn_itemERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEERK9string_idI5itypeEjiRK10time_pointi(
    map *self, const tripoint_bub_ms &p, const itype_id &type, unsigned quantity, int charges,
    const time_point &birthday, int damlevel )
{
    const bool freed = recording() && T.phase != turn_phase::outside;
    if( freed ) {
        foreign_call( "Items", "map::spawn_item", "\"at\":" + xyz( p ) + ",\"item\":" + quote( type.str() ) +
                      ",\"quantity\":" + std::to_string( quantity ), RA );
    }
    __real__ZN3map10spawn_itemERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEERK9string_idI5itypeEjiRK10time_pointi(
        self, p, type, quantity, charges, birthday, damlevel );
    if( freed ) {
        foreign_ret( "Items", "map::spawn_item", "" );
    }
}

// -- Ports: Combat (effects applied, as the Fields recorder wraps them) ----------------

// An effect a round of a monster's gun puts on the monster it hit: Combat's
// answer for the round (`projectile_attack`'s `harmed`), and its processing on
// the monster (`monster::process_one_effect`, such as a bleed's
// `one_in( 9 )`), Monsters' own, after the shot.
template<typename Add>
void shot_effect_added( Creature *self, const std::string &id, int turns, int intensity, void *ret_addr,
                        Add add )
{
    if( !targets_shot( self ) ) {
        add();
        return;
    }
    shot.effects += std::string( shot.effects.empty() ? "" : "," ) + "[" + quote( id ) + "," +
                    std::to_string( turns ) + "," + std::to_string( intensity ) + "]";
    foreign_call( "Monsters", "monster::add_effect", "\"monster\":" + creature_ref( self ) + after_the_shot,
                  ret_addr );
    shot.combat_part = false;
    add();
    shot.combat_part = true;
    foreign_ret( "Monsters", "monster::add_effect", "" );
}

using efftype_ref = const string_id<effect_type> &;
using bp_ref = const string_id<body_part_type> &;

// Harm landing on a monster through Combat's `deal_damage` (#40): its hit
// points before (`hp` in the call) and, in the `ret`, each effect Combat put
// on it as the Harm landed (a bleed from a deep cut), `[id, turns,
// intensity]` as it stands on the monster after the call.
const Creature *harm_victim = nullptr;
std::vector<efftype_id> harm_effects;
void harm_puts_on( const Creature *self, const char *port, const efftype_id &id )
{
    if( self == harm_victim && port[0] == 'C' &&
        std::find( harm_effects.begin(), harm_effects.end(), id ) == harm_effects.end() ) {
        harm_effects.push_back( id );
    }
}

// An effect a sprung trap's own code puts on a monster is Monsters' own
// rule (#40): a call back into Monsters, so a replay serves its draws after
// the trap. One Combat puts on it while the trap's Harm lands (a bleed) is
// Combat's, inside its `deal_damage`.
const char *add_effect_port( const Creature *self, void *ret_addr )
{
    return in_trap > 0 && self->is_monster() && called_within( ret_addr, "trapfunc::" ) ? "Monsters" : "Combat";
}

extern "C" void __real__ZN8Creature10add_effectERK6effectbb( Creature *, const effect &, bool, bool );
extern "C" void __wrap__ZN8Creature10add_effectERK6effectbb( Creature *self, const effect &e, bool force,
        bool deferred )
{
    const char *port = add_effect_port( self, RA );
    harm_puts_on( self, port, e.get_id() );
    if( port[0] == 'M' ) {
        trap_effects += std::string( trap_effects.empty() ? "" : "," ) + "[" + quote( e.get_id().str() ) + "," +
                        std::to_string( to_turns<int>( e.get_duration() ) ) + "," + std::to_string( e.get_intensity() ) + "]";
    }
    foreign_call( port, "Creature::add_effect", "\"creature\":" + creature_ref( self ) + ",\"eff\":" +
                  quote( e.get_id().str() ) + ",\"dur\":" + std::to_string( to_turns<int>( e.get_duration() ) ) +
                  ",\"intensity\":" + std::to_string( e.get_intensity() ) + ",\"bp\":" + quote( e.get_bp().str() ),
                  RA );
    shot_effect_added( self, e.get_id().str(), to_turns<int>( e.get_duration() ), e.get_intensity(), RA, [&] {
        __real__ZN8Creature10add_effectERK6effectbb( self, e, force, deferred );
    } );
    foreign_ret( port, "Creature::add_effect", "" );
}

extern "C" void
__real__ZN8Creature10add_effectERK9string_idI11effect_typeERK13time_durationRKS0_I14body_part_typeEibb(
    Creature *, efftype_ref, const time_duration &, bp_ref, int, bool, bool );
extern "C" void
__wrap__ZN8Creature10add_effectERK9string_idI11effect_typeERK13time_durationRKS0_I14body_part_typeEibb(
    Creature *self, efftype_ref id, const time_duration &dur, bp_ref bp, int intensity, bool force,
    bool deferred )
{
    const char *port = add_effect_port( self, RA );
    harm_puts_on( self, port, id );
    if( port[0] == 'M' ) {
        trap_effects += std::string( trap_effects.empty() ? "" : "," ) + "[" + quote( id.str() ) + "," +
                        std::to_string( to_turns<int>( dur ) ) + "," + std::to_string( intensity ) + "]";
    }
    foreign_call( port, "Creature::add_effect", "\"creature\":" + creature_ref( self ) + ",\"eff\":" +
                  quote( id.str() ) + ",\"dur\":" + std::to_string( to_turns<int>( dur ) ) + ",\"intensity\":" +
                  std::to_string( intensity ) + ",\"bp\":" + quote( bp.str() ), RA );
    shot_effect_added( self, id.str(), to_turns<int>( dur ), intensity, RA, [&] {
        __real__ZN8Creature10add_effectERK9string_idI11effect_typeERK13time_durationRKS0_I14body_part_typeEibb(
            self, id, dur, bp, intensity, force, deferred );
    } );
    foreign_ret( port, "Creature::add_effect", "" );
}

extern "C" dealt_projectile_attack
__real__Z17projectile_attackRK10projectileRKN6coords11coord_pointI8tripointLNS2_6originE2ELNS2_5scaleE0EEES9_RK18dispersion_sourcesP8CreatureP4itemPK7vehicleb(
    const projectile &, const tripoint_bub_ms &, const tripoint_bub_ms &, const dispersion_sources &, Creature *,
    item *, const vehicle *, bool );
extern "C" dealt_projectile_attack
__wrap__Z17projectile_attackRK10projectileRKN6coords11coord_pointI8tripointLNS2_6originE2ELNS2_5scaleE0EEES9_RK18dispersion_sourcesP8CreatureP4itemPK7vehicleb(
    const projectile &proj, const tripoint_bub_ms &source, const tripoint_bub_ms &target,
    const dispersion_sources &dispersion, Creature *origin, item *source_weapon, const vehicle *in_veh, bool first )
{
    foreign_call( "Combat", "projectile_attack", "\"from\":" + xyz( source ) + ",\"aim\":" + xyz( target ) +
                  ",\"origin\":" + creature_ref( origin ), RA );
    // A projectile fired inside a round (a defence the round set off,
    // ballistics.cpp:737) keeps the round's own hits.
    std::string round_hits = std::move( shot.harmed );
    shot.harmed.clear();
    dealt_projectile_attack r =
        __real__Z17projectile_attackRK10projectileRKN6coords11coord_pointI8tripointLNS2_6originE2ELNS2_5scaleE0EEES9_RK18dispersion_sourcesP8CreatureP4itemPK7vehicleb(
            proj, source, target, dispersion, origin, source_weapon, in_veh, first );
    // A round of a monster's gun: each monster it hit, the damage it dealt
    // (the hit points it took off) and the effects it put on, in order.
    const std::string harm = shot.firing ? ",\"harmed\":[" + shot.harmed + "]" : "";
    shot.harmed = std::move( round_hits );
    foreign_ret( "Combat", "projectile_attack", "\"end\":" + xyz( r.end_point ) + ",\"hit\":" +
                 creature_ref( r.hit_critter ) + harm );
    return r;
}

// A round hitting a monster (`monster::deal_projectile_attack`, from
// ballistics.cpp:622): Combat's part (`Creature::deal_projectile_attack`,
// from monster.cpp:2628) deals the Harm; then the monster reacts to the hit
// (`monster::on_hit`), Monsters' own, recorded from the end of Combat's part
// to the end of the round.
extern "C" void __real__ZN7monster22deal_projectile_attackEP8CreatureP4itemR23dealt_projectile_attackb(
    monster *, Creature *, item *, dealt_projectile_attack &, bool );
extern "C" void __wrap__ZN7monster22deal_projectile_attackEP8CreatureP4itemR23dealt_projectile_attackb(
    monster *self, Creature *source, item *source_weapon, dealt_projectile_attack &attack, bool manual_retaliation )
{
    if( !shot.firing ) {
        __real__ZN7monster22deal_projectile_attackEP8CreatureP4itemR23dealt_projectile_attackb( self, source,
                source_weapon, attack, manual_retaliation );
        return;
    }
    const monster *outer = shot.target;
    shot.target = self;
    __real__ZN7monster22deal_projectile_attackEP8CreatureP4itemR23dealt_projectile_attackb( self, source,
            source_weapon, attack, manual_retaliation );
    if( shot.on_hit_open ) {
        shot.on_hit_open = false;
        foreign_ret( "Monsters", "monster::on_hit", "\"hp\":" + std::to_string( self->get_hp() ) );
    }
    shot.target = outer;
}

extern "C" void __real__ZN8Creature22deal_projectile_attackEPS_P4itemR23dealt_projectile_attack( Creature *,
        Creature *, item *, dealt_projectile_attack & );
extern "C" void __wrap__ZN8Creature22deal_projectile_attackEPS_P4itemR23dealt_projectile_attack( Creature *self,
        Creature *source, item *source_weapon, dealt_projectile_attack &attack )
{
    const bool round = shot.firing && self != nullptr && self == shot.target && !shot.combat_part;
    shot.combat_part = round || shot.combat_part;
    if( round ) {
        shot.effects.clear();
    }
    __real__ZN8Creature22deal_projectile_attackEPS_P4itemR23dealt_projectile_attack( self, source, source_weapon,
            attack );
    if( !round ) {
        return;
    }
    shot.combat_part = false;
    if( attack.hit_critter != self ) {
        return;
    }
    shot.harmed += std::string( shot.harmed.empty() ? "" : "," ) + "[" + creature_ref( self ) + "," +
                   std::to_string( attack.dealt_dam.total_damage() ) + ",[" + shot.effects + "]]";
    if( !shot.target->is_hallucination() ) {
        foreign_call( "Monsters", "monster::on_hit", "\"monster\":" + creature_ref( self ) + ",\"source\":" +
                      creature_ref( source ) + after_the_shot, RA );
        shot.on_hit_open = true;
    }
}

// -- Ports: Combat and the Reality bubble for the gun and leap actors (#42) ------------
// A monster's gun attack (`gun_actor::shoot`, mattack_actors.cpp) checks the
// gun it made has the ammunition to fire (`item::ammo_sufficient`), and fires
// it through a stand-in shooter on the monster's tile (`ranged::fire_gun`):
// both are Combat's calls, recorded only from that caller. The monster is
// the one on the shooter's tile (the stand-in isn't in the creature tracker).

extern "C" bool __real__ZNK4item15ammo_sufficientEi( const item *, int );
extern "C" bool __wrap__ZNK4item15ammo_sufficientEi( const item *self, int qty )
{
    const bool ours = recording() && called_within( RA, "gun_actor::shoot" );
    if( ours ) {
        foreign_call( "Combat", "item::ammo_sufficient", "\"gun\":" + quote( self->typeId().str() ) + ",\"ammo\":" +
                      quote( self->ammo_current().str() ) + ",\"charges\":" + std::to_string( self->ammo_remaining() ) +
                      ",\"capacity\":" + std::to_string( self->ammo_capacity() ) + ",\"qty\":" + std::to_string( qty ), RA );
    }
    const bool r = __real__ZNK4item15ammo_sufficientEi( self, qty );
    if( ours ) {
        foreign_ret( "Combat", "item::ammo_sufficient", "\"r\":" + b( r ) );
    }
    return r;
}

// The stand-in shooter `gun_actor::shoot` makes (a `standard_npc` with the
// attack's stats and skills): its stats, the skills it doesn't have at the
// stand-in's default level (8), whether its shots never land critical hits,
// and whether it follows the player (a friendly monster's).
std::string shooter_json( const Character &who )
{
    constexpr int stand_in_skill = 8;
    std::string skills;
    for( const Skill &skill : Skill::skills ) {
        const int level = who.get_skill_level( skill.ident() );
        if( level != stand_in_skill ) {
            skills += std::string( skills.empty() ? "" : "," ) + quote( skill.ident().str() ) + ":" +
                      std::to_string( level );
        }
    }
    const npc *stand_in = dynamic_cast<const npc *>( &who );
    return "{\"str\":" + std::to_string( who.str_cur ) + ",\"dex\":" + std::to_string( who.dex_cur ) +
           ",\"int\":" + std::to_string( who.int_cur ) + ",\"per\":" + std::to_string( who.per_cur ) +
           ",\"skills\":{" + skills + "},\"no_crits\":" + b( who.has_trait( trait_id( "NO_RANGED_CRIT" ) ) ) +
           ",\"follows\":" + b( stand_in != nullptr && stand_in->get_attitude() == NPCATT_FOLLOW ) + "}";
}

extern "C" int __real__ZN6ranged8fire_gunER9CharacterRKN6coords11coord_pointI8tripointLNS2_6originE2ELNS2_5scaleE0EEEi(
    Character &, const tripoint_bub_ms &, int );
extern "C" int __wrap__ZN6ranged8fire_gunER9CharacterRKN6coords11coord_pointI8tripointLNS2_6originE2ELNS2_5scaleE0EEEi(
    Character &who, const tripoint_bub_ms &target, int shots )
{
    const bool ours = recording() && called_within( RA, "gun_actor::shoot" );
    if( ours ) {
        const monster *attacker = g->critter_at<monster>( who.bub_pos() );
        const item &gun = who.primary_weapon();
        foreign_call( "Combat", "ranged::fire_gun", "\"attacker\":" + creature_ref( attacker ) + ",\"aim\":" +
                      xyz( target ) + ",\"shots\":" + std::to_string( shots ) + ",\"gun\":" +
                      quote( gun.typeId().str() ) + ",\"mode\":" + quote( gun.gun_get_mode_id().str() ) +
                      ",\"ammo\":" + quote( gun.ammo_current().str() ) + ",\"charges\":" +
                      std::to_string( gun.ammo_remaining() ) + ",\"shooter\":" + shooter_json( who ), RA );
    }
    const bool outer = shot.firing;
    shot.firing = ours || outer;
    const int r = __real__ZN6ranged8fire_gunER9CharacterRKN6coords11coord_pointI8tripointLNS2_6originE2ELNS2_5scaleE0EEEi(
                      who, target, shots );
    shot.firing = outer;
    if( ours ) {
        foreign_ret( "Combat", "ranged::fire_gun", "\"r\":" + std::to_string( r ) );
    }
    return r;
}

// The clearest straight line between two tiles (`map::find_clear_path`), the
// Reality bubble's answer: a read, so a single `call` mark with the line `r`.
extern "C" std::vector<tripoint_bub_ms>
__real__ZNK3map15find_clear_pathERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES7_(
    const map *, const tripoint_bub_ms &, const tripoint_bub_ms & );
extern "C" std::vector<tripoint_bub_ms>
__wrap__ZNK3map15find_clear_pathERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES7_(
    const map *self, const tripoint_bub_ms &from, const tripoint_bub_ms &to )
{
    std::vector<tripoint_bub_ms> r =
        __real__ZNK3map15find_clear_pathERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES7_( self,
                from, to );
    if( recording() ) {
        std::string line;
        for( const tripoint_bub_ms &p : r ) {
            line += ( line.empty() ? "" : "," ) + xyz( p );
        }
        draw_recorder::mark( "call", "\"port\":\"RealityBubble\",\"fn\":\"map::find_clear_path\",\"from\":" +
                             xyz( from ) + ",\"to\":" + xyz( to ) + ",\"r\":[" + line + "]" + call_pc( RA ) );
    }
    return r;
}

// Whether a tile is in sunlight (`game::is_in_sunlight`): Light's answer, a
// read, from a monster's own code (a SUNDEATH monster weighing a step or
// burning, #40) and from `gun_actor::try_target` (a gun attack that needs
// the sun, #42).
extern "C" bool __real__ZN4game14is_in_sunlightERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEE(
    game *, const tripoint_bub_ms & );
extern "C" bool __wrap__ZN4game14is_in_sunlightERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEE(
    game *self, const tripoint_bub_ms &p )
{
    const bool r = __real__ZN4game14is_in_sunlightERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEE( self,
                   p );
    if( recording() && ( called_from( RA, "monster::" ) || called_within( RA, "gun_actor::try_target" ) ) ) {
        draw_recorder::mark( "call", "\"port\":\"Light\",\"fn\":\"game::is_in_sunlight\",\"at\":" + xyz( p ) +
                             ",\"r\":" + b( r ) + call_pc( RA ) );
    }
    return r;
}

// -- Ports: Characters (effects read) ---------------------------------------------------
// The `has_effect` mark: a monster's lifecycle asking whether a character
// next to it is grabbed (monster::process_turn's "Persist grabs" loop), the
// answer Characters gives. A pure read with no draws, so a mark, not a call.
// Every other has_effect (on monsters, from elsewhere) is not Monsters'
// question of a Port and is passed straight through.

extern "C" bool __real__ZNK8Creature10has_effectERK9string_idI11effect_typeE( const Creature *, efftype_ref );
extern "C" bool __wrap__ZNK8Creature10has_effectERK9string_idI11effect_typeE( const Creature *self,
        efftype_ref id )
{
    const bool has = __real__ZNK8Creature10has_effectERK9string_idI11effect_typeE( self, id );
    // A grabbing monster asking whether the player next to it is grabbed
    // (monster::process_turn), and a grabbed monster asking whether a
    // character next to it holds it (`adjacent_grabber_for`, from
    // monster::move_effects, #40).
    bool asked = false;
    if( recording() && !self->is_monster() ) {
        if( id.str() == "grabbed" ) {
            asked = called_from( RA, "monster::process_turn" );
        } else if( id.str() == "grabbing" ) {
            for( const frame &f : where->frames( rel( RA ) ) ) {
                asked = asked || f.function.find( "adjacent_grabber_for" ) != std::string::npos;
            }
        }
    }
    if( asked ) {
        draw_recorder::mark( "has_effect", "\"character\":" + creature_ref( self ) + ",\"effect\":" +
                             quote( id.str() ) + ",\"has\":" + b( has ) );
    }
    return has;
}

// -- Ports: NPC society ------------------------------------------------------------------

extern "C" mf_attitude __real__ZNK10monfaction8attitudeERK6int_idIS_E( const monfaction *, const mfaction_id & );
extern "C" mf_attitude __wrap__ZNK10monfaction8attitudeERK6int_idIS_E( const monfaction *self,
        const mfaction_id &other )
{
    const mf_attitude r = __real__ZNK10monfaction8attitudeERK6int_idIS_E( self, other );
    if( recording() ) {
        draw_recorder::mark( "call", "\"port\":\"NpcSociety\",\"fn\":\"monfaction::attitude\",\"faction\":" +
                             quote( self->id.str() ) + ",\"other\":" + quote( other.id().str() ) + ",\"r\":" +
                             std::to_string( static_cast<int>( r ) ) + call_pc( RA ) );
    }
    return r;
}

extern "C" void __real__ZN3npc11on_attackedERK8Creature( npc *, const Creature & );
extern "C" void __wrap__ZN3npc11on_attackedERK8Creature( npc *self, const Creature &attacker )
{
    foreign_call( "NpcSociety", "npc::on_attacked", "\"npc\":" + creature_ref( self ) + ",\"attacker\":" +
                  creature_ref( &attacker ), RA );
    __real__ZN3npc11on_attackedERK8Creature( self, attacker );
    foreign_ret( "NpcSociety", "npc::on_attacked", "" );
}

// -- Ports: Scripting ----------------------------------------------------------------

extern "C" sol::table
__real__ZN4cata9run_hooksESt17basic_string_viewIcSt11char_traitsIcEESt8functionIFvRN3sol16basic_table_coreILb0ENS5_15basic_referenceILb0EEEEEEERKNS_9hook_optsE(
    std::string_view, std::function<void( sol::table & )>, const cata::hook_opts & );
extern "C" sol::table
__wrap__ZN4cata9run_hooksESt17basic_string_viewIcSt11char_traitsIcEESt8functionIFvRN3sol16basic_table_coreILb0ENS5_15basic_referenceILb0EEEEEEERKNS_9hook_optsE(
    std::string_view name, std::function<void( sol::table & )> init, const cata::hook_opts &opts )
{
    foreign_call( "Scripting", "cata::run_hooks", "\"hook\":" + quote( std::string( name ) ), RA );
    sol::table r =
        __real__ZN4cata9run_hooksESt17basic_string_viewIcSt11char_traitsIcEESt8functionIFvRN3sol16basic_table_coreILb0ENS5_15basic_referenceILb0EEEEEEERKNS_9hook_optsE(
            name, std::move( init ), opts );
    foreign_ret( "Scripting", "cata::run_hooks", "" );
    return r;
}

// -- Ports: Pathfinding (a temporary seam) -------------------------------------------

extern "C" std::vector<tripoint_bub_ms>
__real__ZN11Pathfinding5routeEN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES5_St8optionalI19PathfindingSettingsES6_I13RouteSettingsE(
    tripoint_bub_ms, tripoint_bub_ms, std::optional<PathfindingSettings>, std::optional<RouteSettings> );
extern "C" std::vector<tripoint_bub_ms>
__wrap__ZN11Pathfinding5routeEN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES5_St8optionalI19PathfindingSettingsES6_I13RouteSettingsE(
    tripoint_bub_ms from, tripoint_bub_ms to, std::optional<PathfindingSettings> path_settings,
    std::optional<RouteSettings> route_settings )
{
    foreign_call( "Pathfinding", "Pathfinding::route", "\"from\":" + xyz( from ) + ",\"to\":" + xyz( to ), RA );
    std::vector<tripoint_bub_ms> r =
        __real__ZN11Pathfinding5routeEN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES5_St8optionalI19PathfindingSettingsES6_I13RouteSettingsE(
            from, to, path_settings, route_settings );
    std::string route;
    for( const auto &p : r ) {
        route += ( route.empty() ? "" : "," ) + xyz( p );
    }
    foreign_ret( "Pathfinding", "Pathfinding::route", "\"route\":[" + route + "]" );
    return r;
}

extern "C" std::vector<tripoint_abs_ms>
__real__ZN11Pathfinding5routeEN6coords11coord_pointI8tripointLNS0_6originE1ELNS0_5scaleE0EEES5_St8optionalI19PathfindingSettingsES6_I13RouteSettingsE(
    tripoint_abs_ms, tripoint_abs_ms, std::optional<PathfindingSettings>, std::optional<RouteSettings> );
extern "C" std::vector<tripoint_abs_ms>
__wrap__ZN11Pathfinding5routeEN6coords11coord_pointI8tripointLNS0_6originE1ELNS0_5scaleE0EEES5_St8optionalI19PathfindingSettingsES6_I13RouteSettingsE(
    tripoint_abs_ms from, tripoint_abs_ms to, std::optional<PathfindingSettings> path_settings,
    std::optional<RouteSettings> route_settings )
{
    foreign_call( "Pathfinding", "Pathfinding::route", "\"from\":" + xyz( from ) + ",\"to\":" + xyz( to ), RA );
    std::vector<tripoint_abs_ms> r =
        __real__ZN11Pathfinding5routeEN6coords11coord_pointI8tripointLNS0_6originE1ELNS0_5scaleE0EEES5_St8optionalI19PathfindingSettingsES6_I13RouteSettingsE(
            from, to, path_settings, route_settings );
    std::string route;
    for( const auto &p : r ) {
        route += ( route.empty() ? "" : "," ) + xyz( p );
    }
    foreign_ret( "Pathfinding", "Pathfinding::route", "\"route\":[" + route + "]" );
    return r;
}

// The legacy route (map::route), which monsters ask when
// USE_LEGACY_PATHFINDING is on and for a few short moves.
extern "C" std::vector<tripoint_bub_ms>
__real__ZNK3map5routeERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES7_RK20pathfinding_settingsRKSt3setIS5_St4lessIS5_ESaIS5_EE(
    const map *, const tripoint_bub_ms &, const tripoint_bub_ms &, const pathfinding_settings &,
    const std::set<tripoint_bub_ms> & );
extern "C" std::vector<tripoint_bub_ms>
__wrap__ZNK3map5routeERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES7_RK20pathfinding_settingsRKSt3setIS5_St4lessIS5_ESaIS5_EE(
    const map *self, const tripoint_bub_ms &from, const tripoint_bub_ms &to, const pathfinding_settings &settings,
    const std::set<tripoint_bub_ms> &closed )
{
    foreign_call( "Pathfinding", "map::route", "\"from\":" + xyz( from ) + ",\"to\":" + xyz( to ), RA );
    std::vector<tripoint_bub_ms> r =
        __real__ZNK3map5routeERKN6coords11coord_pointI8tripointLNS0_6originE2ELNS0_5scaleE0EEES7_RK20pathfinding_settingsRKSt3setIS5_St4lessIS5_ESaIS5_EE(
            self, from, to, settings, closed );
    std::string route;
    for( const auto &p : r ) {
        route += ( route.empty() ? "" : "," ) + xyz( p );
    }
    foreign_ret( "Pathfinding", "map::route", "\"route\":[" + route + "]" );
    return r;
}

// -- Ports: Hand-written specials (a temporary seam) ---------------------------------
// build.sh lists BN's hand-written special attacks, death effects and
// defences in monsters_specials.inc; Content's tables take their addresses in
// another object file, so --wrap reaches them.

#define SPECIAL_ATTACK( sym, name ) \
    extern "C" bool __real_##sym( monster * ); \
    extern "C" bool __wrap_##sym( monster *z ) { \
        foreign_call( "HandWrittenSpecials", "mattack::" name, "\"monster\":" + identity_object( *z ) + \
                      ",\"moves\":" + std::to_string( z->moves ), RA ); \
        const bool r = __real_##sym( z ); \
        foreign_ret( "HandWrittenSpecials", "mattack::" name, "\"r\":" + b( r ) + ",\"moves\":" + \
                     std::to_string( z->moves ) ); \
        return r; \
    }
#define DEATH_EFFECT( sym, name ) \
    extern "C" void __real_##sym( monster & ); \
    extern "C" void __wrap_##sym( monster &z ) { \
        foreign_call( "HandWrittenSpecials", "mdeath::" name, "\"monster\":" + identity_object( z ), RA ); \
        __real_##sym( z ); \
        foreign_ret( "HandWrittenSpecials", "mdeath::" name, "" ); \
    }
#define DEFENCE( sym, name ) \
    extern "C" void __real_##sym( monster &, Creature *, const dealt_projectile_attack * ); \
    extern "C" void __wrap_##sym( monster &z, Creature *source, const dealt_projectile_attack *proj ) { \
        foreign_call( "HandWrittenSpecials", "mdefense::" name, "\"monster\":" + identity_object( z ) + \
                      ",\"source\":" + creature_ref( source ), RA ); \
        __real_##sym( z, source, proj ); \
        foreign_ret( "HandWrittenSpecials", "mdefense::" name, "" ); \
    }
#include "monsters_specials.inc"

// -- Ports: Combat through virtual calls ------------------------------------------------
// A virtual call goes through the vtable, which --wrap never sees, so the
// vtables of the creature classes are patched at start: every slot holding
// the function gets the wrapper, which calls the function itself.

namespace
{
using melee_attack_fn = int ( * )( Creature *, Creature *, int );
using melee_hit_fn = void ( * )( Creature *, Creature *, int, bool, const damage_instance &, dealt_damage_instance & );
using deal_damage_fn = dealt_damage_instance( * )( Creature *, Creature *, bodypart_id, const damage_instance & );
melee_attack_fn real_deal_melee_attack = nullptr;
melee_hit_fn real_deal_melee_hit = nullptr;
deal_damage_fn real_creature_deal_damage = nullptr;
deal_damage_fn real_character_deal_damage = nullptr;

std::string damage_json( const damage_instance &d )
{
    std::string out;
    for( const damage_unit &u : d.damage_units ) {
        out += std::string( out.empty() ? "" : "," ) + "[" + quote( name_by_dt( u.type ) ) + "," + num( u.amount ) + "," +
               num( u.res_pen ) + "," + num( u.damage_multiplier ) + "," + num( u.res_mult ) + "]";
    }
    return "[" + out + "]";
}

// What a hit dealt of each damage type, through the armour: the types it
// dealt anything of, by BN's name.
std::string dealt_json( const dealt_damage_instance &dealt )
{
    std::string out;
    for( size_t i = 0; i < dealt.dealt_dams.size(); ++i ) {
        const int amount = dealt.dealt_dams[i];
        if( amount != 0 ) {
            out += std::string( out.empty() ? "" : "," ) +
                   quote( name_by_dt( static_cast<damage_type>( i ) ) ) + ":" + std::to_string( amount );
        }
    }
    return "{" + out + "}";
}

// The Arbitrary orders a monster's lifecycle walks (ADR 0007, #41), recorded
// in its lifecycle unit when its effects are processed: its effects, in the
// hash order of BN's effects map (`monster::process_effects_internal`,
// monster.cpp:3898), when it has two or more not removed; and its type's
// regeneration modifiers, in the order of BN's std::map of them (interned id
// order, monster.cpp:3910), when the type has two or more.
using process_effects_fn = void ( * )( monster * );
process_effects_fn real_process_effects_internal = nullptr;
void note_lifecycle_orders( const monster &m )
{
    if( T.phase != turn_phase::lifecycle || T.lifecycle_current != &m ) {
        fail( "a " + m.type->id.str() + "'s effects are processed outside its lifecycle unit: not a "
              "recordable case" );
    }
    std::string effects;
    std::set<std::string> seen;
    for( const auto &by_type : m.get_effects() ) {
        for( const auto &on : by_type.second ) {
            if( on.second.is_removed() ) {
                continue;
            }
            if( !seen.insert( by_type.first.str() ).second ) {
                fail( "a " + m.type->id.str() + " has " + by_type.first.str() + " on two body parts: not a "
                      "recordable case" );
            }
            effects += std::string( effects.empty() ? "" : "," ) + quote( by_type.first.str() );
        }
    }
    if( seen.size() >= 2 ) {
        draw_recorder::mark( "order", "\"what\":\"effects\",\"at\":" + xyz( m.abs_pos() ) + ",\"effects\":[" +
                             effects + "]" );
    }
    if( m.type->regeneration_modifiers.size() >= 2 ) {
        std::string modifiers;
        for( const auto &modifier : m.type->regeneration_modifiers ) {
            modifiers += std::string( modifiers.empty() ? "" : "," ) + quote( modifier.first.str() );
        }
        draw_recorder::mark( "order", "\"what\":\"regeneration_modifiers\",\"type\":" + quote( m.type->id.str() ) +
                             ",\"effects\":[" + modifiers + "]" );
    }
}
void wrap_process_effects_internal( monster *self )
{
    if( recording() ) {
        note_lifecycle_orders( *self );
    }
    real_process_effects_internal( self );
}

int wrap_deal_melee_attack( Creature *self, Creature *source, int hitroll )
{
    foreign_call( "Combat", "Creature::deal_melee_attack", "\"target\":" + creature_ref( self ) + ",\"source\":" +
                  creature_ref( source ) + ",\"hitroll\":" + std::to_string( hitroll ), RA );
    const int r = real_deal_melee_attack( self, source, hitroll );
    foreign_ret( "Combat", "Creature::deal_melee_attack", "\"r\":" + std::to_string( r ) );
    return r;
}
void wrap_deal_melee_hit( Creature *self, Creature *source, int hit_spread, bool critical,
                          const damage_instance &d, dealt_damage_instance &dealt )
{
    foreign_call( "Combat", "Creature::deal_melee_hit", "\"target\":" + creature_ref( self ) + ",\"source\":" +
                  creature_ref( source ) + ",\"hit_spread\":" + std::to_string( hit_spread ) + ",\"critical\":" +
                  b( critical ) + ",\"harm\":" + damage_json( d ), RA );
    real_deal_melee_hit( self, source, hit_spread, critical, d, dealt );
    foreign_ret( "Combat", "Creature::deal_melee_hit", "\"total\":" + std::to_string( dealt.total_damage() ) +
                 ",\"bp\":" + quote( dealt.bp_hit.str() ) + ",\"dealt\":" + dealt_json( dealt ) + ",\"hp\":" +
                 std::to_string( self->get_hp() ) );
}
// A monster's armour against each damage type Monsters gives Combat with a
// Harm (`monster::get_armor_type` on the body part hit), by type name.
std::string monster_armour_json( const Creature &self, bodypart_id bp )
{
    static const std::pair<const char *, damage_type> types[] = {
        { "bash", DT_BASH }, { "cut", DT_CUT }, { "stab", DT_STAB },
        { "bullet", DT_BULLET }, { "acid", DT_ACID }, { "heat", DT_HEAT },
    };
    std::string out;
    for( const auto &[name, type] : types ) {
        out += std::string( out.empty() ? "{" : "," ) + quote( name ) + ":" +
               std::to_string( self.get_armor_type( type, bp ) );
    }
    return out + "}";
}
dealt_damage_instance deal_damage_with( deal_damage_fn real, Creature *self, Creature *source, bodypart_id bp,
                                        const damage_instance &d, void *ret_addr )
{
    if( in_trap > 0 && self == trap_victim ) {
        trap_harms += std::string( trap_harms.empty() ? "" : "," ) + damage_json( d );
    }
    const bool on_monster = self->is_monster();
    foreign_call( "Combat", "Creature::deal_damage", "\"victim\":" + creature_ref( self ) + ",\"source\":" +
                  creature_ref( source ) + ",\"bp\":" + quote( bp.id().str() ) + ",\"harm\":" + damage_json( d ) +
                  ( on_monster ? ",\"hp\":" + std::to_string( self->get_hp() ) + ",\"armour\":" +
                    monster_armour_json( *self, bp ) : std::string() ),
                  ret_addr );
    const Creature *outer_victim = harm_victim;
    std::vector<efftype_id> outer_effects = std::move( harm_effects );
    harm_victim = on_monster ? self : nullptr;
    harm_effects.clear();
    dealt_damage_instance r = real( self, source, bp, d );
    std::string effects;
    for( const efftype_id &id : harm_effects ) {
        const int intensity = self->get_effect_int( id );
        if( intensity > 0 ) {
            effects += std::string( effects.empty() ? "" : "," ) + "[" + quote( id.str() ) + "," +
                       std::to_string( to_turns<int>( self->get_effect_dur( id ) ) ) + "," + std::to_string( intensity ) + "]";
        }
    }
    harm_victim = outer_victim;
    harm_effects = std::move( outer_effects );
    foreign_ret( "Combat", "Creature::deal_damage", "\"total\":" + std::to_string( r.total_damage() ) + ",\"hp\":" +
                 std::to_string( self->get_hp() ) + ( on_monster ? ",\"effects\":[" + effects + "]" : std::string() ) );
    return r;
}
dealt_damage_instance wrap_creature_deal_damage( Creature *self, Creature *source, bodypart_id bp,
        const damage_instance &d )
{
    return deal_damage_with( real_creature_deal_damage, self, source, bp, d, RA );
}
dealt_damage_instance wrap_character_deal_damage( Creature *self, Creature *source, bodypart_id bp,
        const damage_instance &d )
{
    return deal_damage_with( real_character_deal_damage, self, source, bp, d, RA );
}

// A creature hit reacts (`Creature::on_hit`, virtual): a character's
// reaction is Combat's, a monster's is Monsters' own rule. A monster's is
// recorded as a call back into Monsters (`"port":"Monsters"`), so a replay
// can tell its draws from the Combat call they sit in (`deal_melee_hit`).
using on_hit_fn = void ( * )( Creature *, Creature *, bodypart_id, const dealt_projectile_attack * );
on_hit_fn real_character_on_hit = nullptr;
on_hit_fn real_monster_on_hit = nullptr;
void wrap_character_on_hit( Creature *self, Creature *source, bodypart_id bp, const dealt_projectile_attack *proj )
{
    foreign_call( "Combat", "Character::on_hit", "\"target\":" + creature_ref( self ) + ",\"source\":" +
                  creature_ref( source ) + ",\"bp\":" + quote( bp.id().str() ) + ",\"projectile\":" +
                  b( proj != nullptr ), RA );
    real_character_on_hit( self, source, bp, proj );
    foreign_ret( "Combat", "Character::on_hit", "\"hp\":" + std::to_string( self->get_hp() ) );
}
void wrap_monster_on_hit( Creature *self, Creature *source, bodypart_id bp, const dealt_projectile_attack *proj )
{
    foreign_call( "Monsters", "monster::on_hit", "\"monster\":" + creature_ref( self ) + ",\"source\":" +
                  creature_ref( source ) + ",\"bp\":" + quote( bp.id().str() ) + ",\"projectile\":" +
                  b( proj != nullptr ), RA );
    real_monster_on_hit( self, source, bp, proj );
    const monster *m = dynamic_cast<const monster *>( self );
    foreign_ret( "Monsters", "monster::on_hit", "\"hp\":" + std::to_string( self->get_hp() ) +
                 ( m == nullptr ? std::string() : ",\"anger\":" + std::to_string( m->anger ) + ",\"morale\":" +
                   std::to_string( m->morale ) ) );
}

// A monster breaking free of a character's grab takes the character's
// `grabbing` off (`Creature::remove_effect`, virtual, from
// monster::move_effects, #40): Combat's call. Every other removal passes
// straight through.
using remove_effect_fn = bool ( * )( Creature *, const efftype_id &, const bodypart_str_id & );
remove_effect_fn real_remove_effect = nullptr;
bool wrap_remove_effect( Creature *self, const efftype_id &id, const bodypart_str_id &bp )
{
    const bool freed = recording() && !self->is_monster() && called_within( RA, "monster::move_effects" );
    if( freed ) {
        foreign_call( "Combat", "Creature::remove_effect", "\"target\":" + creature_ref( self ) + ",\"eff\":" +
                      quote( id.str() ) + ",\"bp\":" + quote( bp.str() ), RA );
    }
    const bool r = real_remove_effect( self, id, bp );
    if( freed ) {
        foreign_ret( "Combat", "Creature::remove_effect", "\"r\":" + b( r ) );
    }
    return r;
}
} // namespace

// -- Ports: Combat through link-time wrappers --------------------------------------------

extern "C" float __real__ZN5melee15melee_hit_rangeEf( float );
extern "C" float __wrap__ZN5melee15melee_hit_rangeEf( float accuracy )
{
    foreign_call( "Combat", "melee::melee_hit_range", "\"accuracy\":" + num( accuracy ), RA );
    const float r = __real__ZN5melee15melee_hit_rangeEf( accuracy );
    foreign_ret( "Combat", "melee::melee_hit_range", "\"r\":" + num( r ) );
    return r;
}

extern "C" const bodypart_str_id &__real__ZNK8Creature16select_body_partEPS_i( const Creature *, Creature *, int );
extern "C" const bodypart_str_id &__wrap__ZNK8Creature16select_body_partEPS_i( const Creature *self,
        Creature *source, int hit_roll )
{
    foreign_call( "Combat", "Creature::select_body_part", "\"creature\":" + creature_ref( self ) + ",\"source\":" +
                  creature_ref( source ) + ",\"hit_roll\":" + std::to_string( hit_roll ), RA );
    const bodypart_str_id &r = __real__ZNK8Creature16select_body_partEPS_i( self, source, hit_roll );
    foreign_ret( "Combat", "Creature::select_body_part", "\"bp\":" + quote( r.str() ) );
    return r;
}

extern "C" char _ZTV7monster[];
extern "C" char _ZTV9Character[];
extern "C" char _ZTV6avatar[];
extern "C" char _ZTV3npc[];
extern "C" char _ZTV6player[];
extern "C" char _ZN8Creature17deal_melee_attackEPS_i[];
extern "C" char _ZN8Creature14deal_melee_hitEPS_ibRK15damage_instanceR21dealt_damage_instance[];
extern "C" char _ZN8Creature11deal_damageEPS_6int_idI14body_part_typeERK15damage_instance[];
extern "C" char _ZN9Character11deal_damageEP8Creature6int_idI14body_part_typeERK15damage_instance[];
extern "C" char _ZN9Character6on_hitEP8Creature6int_idI14body_part_typeEPK23dealt_projectile_attack[];
extern "C" char _ZN7monster6on_hitEP8Creature6int_idI14body_part_typeEPK23dealt_projectile_attack[];
extern "C" char _ZN7monster24process_effects_internalEv[];
extern "C" char _ZN8Creature13remove_effectERK9string_idI11effect_typeERKS0_I14body_part_typeE[];

namespace
{
using die_fn = void ( * )( monster *, Creature * );
int patch_slot( char *vtable, void *original, void *wrapper )
{
    // Scan the start of the vtable group (offset-to-top, RTTI, then slots)
    // for the original; 600 slots covers Creature's whole hierarchy.
    void **slots = reinterpret_cast<void **>( vtable );
    const long page = sysconf( _SC_PAGESIZE );
    int patched = 0;
    for( int i = 0; i < 600; ++i ) {
        if( slots[i] == original ) {
            const uintptr_t start = reinterpret_cast<uintptr_t>( &slots[i] ) & ~static_cast<uintptr_t>( page - 1 );
            if( mprotect( reinterpret_cast<void *>( start ), page * 2, PROT_READ | PROT_WRITE ) != 0 ) {
                fail( "cannot make a vtable writable" );
            }
            slots[i] = wrapper;
            ++patched;
        }
    }
    return patched;
}
template<typename Fn>
void patch_virtual( const char *name, char *original, Fn wrapper, Fn &real )
{
    real = reinterpret_cast<Fn>( reinterpret_cast<void *>( original ) );
    int patched = 0;
    for( char *vtable : {
             _ZTV7monster, _ZTV9Character, _ZTV6avatar, _ZTV3npc, _ZTV6player
         } ) {
        patched += patch_slot( vtable, reinterpret_cast<void *>( original ), reinterpret_cast<void *>( wrapper ) );
    }
    if( patched == 0 ) {
        fail( std::string( "no vtable holds " ) + name );
    }
}

void patch_vtables()
{
    patch_virtual( "Creature::deal_melee_attack", _ZN8Creature17deal_melee_attackEPS_i, &wrap_deal_melee_attack,
                   real_deal_melee_attack );
    patch_virtual( "Creature::deal_melee_hit",
                   _ZN8Creature14deal_melee_hitEPS_ibRK15damage_instanceR21dealt_damage_instance, &wrap_deal_melee_hit,
                   real_deal_melee_hit );
    patch_virtual( "Creature::deal_damage", _ZN8Creature11deal_damageEPS_6int_idI14body_part_typeERK15damage_instance,
                   &wrap_creature_deal_damage, real_creature_deal_damage );
    patch_virtual( "Character::deal_damage",
                   _ZN9Character11deal_damageEP8Creature6int_idI14body_part_typeERK15damage_instance,
                   &wrap_character_deal_damage, real_character_deal_damage );
    patch_virtual( "Character::on_hit",
                   _ZN9Character6on_hitEP8Creature6int_idI14body_part_typeEPK23dealt_projectile_attack,
                   &wrap_character_on_hit, real_character_on_hit );
    patch_virtual( "monster::on_hit",
                   _ZN7monster6on_hitEP8Creature6int_idI14body_part_typeEPK23dealt_projectile_attack,
                   &wrap_monster_on_hit, real_monster_on_hit );
    // monster::die is virtual too: the cleanup (Creature_tracker) calls it
    // through the vtable, so its --wrap wrapper goes into the slot as well.
    // Creature::process_effects calls it through the vtable.
    patch_virtual( "monster::process_effects_internal", _ZN7monster24process_effects_internalEv,
                   &wrap_process_effects_internal, real_process_effects_internal );
    patch_virtual( "Creature::remove_effect",
                   _ZN8Creature13remove_effectERK9string_idI11effect_typeERKS0_I14body_part_typeE, &wrap_remove_effect,
                   real_remove_effect );
    die_fn real_die = nullptr;
    patch_virtual( "monster::die", reinterpret_cast<char *>( &__real__ZN7monster3dieEP8Creature ),
                   &__wrap__ZN7monster3dieEP8Creature, real_die );
}
} // namespace

int main( int argc, char **argv )
{
    std::vector<std::string> args( argv + 1, argv + argc );
    if( args.empty() || args.front() != "run" ) {
        std::fprintf( stderr,
                      "usage: monsters_recorder run --bn <bn-src> --user-dir <dir> --layout <file>\n"
                      "                             --seeds 1,2 --turns N --out-dir <dir> [--record] [--case <name>]\n" );
        return 1;
    }
    args.erase( args.begin() );
    char exe[4096];
    const ssize_t n = readlink( "/proc/self/exe", exe, sizeof( exe ) - 1 );
    if( n <= 0 ) {
        fail( "cannot read /proc/self/exe" );
    }
    exe[n] = '\0';
    self_exe = exe;
    resolver whereabouts;
    where = &whereabouts;
    draw_recorder::set_draw_hook( &horde_draw_hook );
    patch_vtables();
    int rc;
    try {
        rc = run( args );
    } catch( const std::exception &e ) {
        std::fprintf( stderr, "monsters_recorder: %s\n", e.what() );
        rc = 1;
    }
    // As the Fields recorder: skip static destructors (BN's Lua state).
    std::fflush( nullptr );
    std::_Exit( rc );
}
