// Turn throughput driver for the Benchmark save (issue #16).
//
// Built from the untouched Baseline sources of the Reference build: it links
// every BN object except main.cpp.o, plus this file (see build.sh). No UI is
// ever drawn: Content loads headlessly, the way BN's tests/test_main.cpp does.
//
//   turn_bench create --bn <bn-src> --user-dir <dir> --world <name> --seed <s>
//                     --start <start_location_id> --out <dir> [--traits a,b|none]
//       Starts a new game at <start_location_id>, saves it in the plain-file
//       world format (save format V1) and copies the world folder to <out>.
//
//   turn_bench run --bn <bn-src> --user-dir <dir> --save <world-dir> --seed <s>
//                  --turns <n> --out <result.json> [--field-map <tsv>]
//       Copies <world-dir> into <user-dir>, seeds BN's engine, loads the save and
//       passes <n> turns with the pause action. It writes the timings, the
//       CLOCK_MONOTONIC window of the turn loop (for perf -k CLOCK_MONOTONIC) and
//       a fingerprint of the end state, so two runs can be checked for equal work.
//       --field-map also writes, at the end, every tile of each z-level of the
//       Reality bubble that holds a field (issue #18): `x y z ter furn rad fields`
//       in absolute map squares, fields as `id:intensity:age_turns` joined by `,`
//       (`-` for none). bench/fields-speed/census_layout.py turns it into a layout.
//
// --user-dir is wiped at start.

// game::start_game() is private (BN's main menu is its friend). Opening it here
// is the only change of access; no BN source is modified. The standard library
// is included first so that the macro never reaches it.
#include <bits/stdc++.h>
#pragma clang diagnostic ignored "-Wkeyword-macro"
#define private public
#include "game.h"
#undef private

#include "avatar.h"
#include "cached_options.h"
#include "calendar.h"
#include "character_turn.h"
#include "color.h"
#include "debug.h"
#include "filesystem.h"
#include "init.h"
#include "language.h"
#include "loading_ui.h"
#include "map/field.h"
#include "map/field_type.h"
#include "map/map.h"
#include "monster.h"
#include "mtype.h"
#include "options.h"
#include "path_info.h"
#include "pldata.h"
#include "player_activity.h"
#include "rng.h"
#include "start_location.h"
#include "type_id.h"
#include "world.h"
#include "worldfactory.h"

#include <algorithm>
#include <cinttypes>
#include <cstdio>
#include <cstdlib>
#include <ctime>
#include <filesystem>
#include <fstream>
#include <map>
#include <sstream>
#include <type_traits>
#include <stdexcept>
#include <string>
#include <tuple>
#include <vector>

// The wall clock is frozen for the whole program (issue #30): this definition
// replaces libc's time() for every caller in the binary, BN and vendored Lua alike.
// Lua seeds its string hashes from time(NULL) when a state is made (lstate.c,
// luai_makeseed), so a run started a second later lays out Lua's tables, and the
// heap they share with BN, differently, and BN walks monsters in heap-address
// order. Frozen, not merely offset, because the state is made a variable time
// into the run. 2026-06-01 00:00 UTC is no holiday of get_holiday_from_time().
// Wall-clock reads through std::chrono or clock_gettime are not frozen; none
// reaches the simulation with animations off.
constexpr std::time_t FROZEN_WALL_CLOCK = 1780272000;

extern "C" std::time_t time( std::time_t *out ) noexcept
{
    if( out != nullptr ) {
        *out = FROZEN_WALL_CLOCK;
    }
    return FROZEN_WALL_CLOCK;
}

namespace
{

namespace fs = std::filesystem;

// The Reference build's settings: parallelism and Approximations off, drawing out.
// Each is recorded in bench/README.md.
const std::vector<std::pair<std::string, std::string>> REFERENCE_OPTIONS = {
    { "MULTITHREADING_ENABLED", "false" },
    { "PARALLEL_MONSTER_PLANNING", "false" },
    { "PARALLEL_MAP_CACHE", "false" },
    { "PARALLEL_SCENT_UPDATE", "false" },
    { "MONSTER_LOD_ENABLED", "false" },
    { "ACTIVITY_MOBILE_BUBBLE_SIZE", "0" },
    { "ACTIVITY_IDLE_BUBBLE_SIZE", "0" },
    { "UNDERGROUND_BUBBLE_SIZE", "0" },
    { "VEHICLE_BUBBLE_SIZE", "0" },
    { "COMBAT_BUBBLE_SIZE", "0" },
    { "LAZY_BORDER", "false" },
    { "SLEEP_SKIP_VEH", "false" },
    { "SLEEP_SKIP_SOUND", "false" },
    { "SLEEP_SKIP_MON", "false" },
    { "SLEEP_SKIP_NPC", "false" },
    { "ACTIVITY_SKIP_VISIBILITY", "false" },
    { "AUTOSAVE", "false" },
    { "SAFEMODE", "false" },
    { "ANIMATIONS", "false" },
    { "COMPUTE_ACCELERATION", "cpu" },
};

// Debug traits the benchmark character carries by default (create --traits
// overrides them), so that the run never ends early and the lab is simulated
// without the player taking part.
const std::vector<std::string> OBSERVER_TRAITS = {
    "DEBUG_NODMG", "DEBUG_CLOAK", "DEBUG_NOSCENT", "DEBUG_SILENT",
};

struct args_t {
    std::string bn, user_dir, world, start, out, save, field_map;
    std::vector<std::string> traits = OBSERVER_TRAITS;
    unsigned seed = 0;
    int turns = 0;
};

args_t parse_args( const std::vector<std::string> &a )
{
    args_t r;
    for( size_t i = 0; i + 1 < a.size(); i += 2 ) {
        const std::string &k = a[i];
        const std::string &v = a[i + 1];
        if( k == "--bn" ) {
            r.bn = v;
        } else if( k == "--user-dir" ) {
            r.user_dir = v;
        } else if( k == "--world" ) {
            r.world = v;
        } else if( k == "--start" ) {
            r.start = v;
        } else if( k == "--out" ) {
            r.out = v;
        } else if( k == "--save" ) {
            r.save = v;
        } else if( k == "--seed" ) {
            r.seed = static_cast<unsigned>( std::stoul( v ) );
        } else if( k == "--traits" ) {
            r.traits.clear();
            std::istringstream ss( v );
            for( std::string t; std::getline( ss, t, ',' ); ) {
                if( !t.empty() && t != "none" ) {
                    r.traits.push_back( t );
                }
            }
        } else if( k == "--field-map" ) {
            r.field_map = v;
        } else if( k == "--turns" ) {
            r.turns = std::stoi( v );
        } else {
            throw std::runtime_error( "unknown argument " + k );
        }
    }
    return r;
}

double monotonic_seconds()
{
    timespec ts{};
    clock_gettime( CLOCK_MONOTONIC, &ts );
    return static_cast<double>( ts.tv_sec ) + static_cast<double>( ts.tv_nsec ) * 1e-9;
}

void apply_reference_options()
{
    for( const auto &[name, value] : REFERENCE_OPTIONS ) {
        if( !get_options().has_option( name ) ) {
            throw std::runtime_error( "no option " + name );
        }
        get_options().get_option( name ).setValue( value );
    }
    get_options().save();
}

// Mirrors init_global_game_state() in BN tests/test_main.cpp, up to the world.
void init_headless( const std::string &bn_dir, const std::string &user_dir )
{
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
    apply_reference_options();
    init_colors();

    g = std::make_unique<game>();
    g->new_game = true;
    g->load_static_data();
}

void load_world_content()
{
    calendar::set_eternal_season( get_option<bool>( "ETERNAL_SEASON" ) );
    calendar::set_season_length( get_option<int>( "SEASON_LENGTH" ) );
    loading_ui ui( false );
    init::load_world_modfiles( ui, g->get_active_world(), SAVE_ARTIFACTS );
}

int create( const args_t &a )
{
    rng_set_engine_seed( a.seed );
    init_headless( a.bn, a.user_dir );
    world_generator->set_active_world( nullptr );
    world_generator->init();
    WORLDINFO *info = world_generator->make_new_world( { mod_id( "bn" ) } );
    if( info == nullptr ) {
        throw std::runtime_error( "cannot make world" );
    }
    info->world_name = a.world;
    info->world_save_format = save_format::V1;
    info->save();
    world_generator->init();
    info = world_generator->get_world( a.world );
    if( info == nullptr ) {
        throw std::runtime_error( "world not found after save: " + a.world );
    }
    world_generator->set_active_world( info );
    load_world_content();

    g->u = avatar();
    g->u.create( character_type::NOW );
    g->u.name = "Bench";
    g->u.random_start_location = false;
    g->u.start_location = start_location_id( a.start );
    for( const std::string &t : a.traits ) {
        g->u.set_mutation( trait_id( t ) );
    }
    if( !g->start_game() ) {
        throw std::runtime_error( "start_game failed" );
    }
    if( !g->save( false ) ) {
        throw std::runtime_error( "save failed" );
    }
    const fs::path world_dir = fs::path( PATH_INFO::savedir() ) / a.world;
    if( fs::exists( world_dir / "map.sqlite3" ) ) {
        throw std::runtime_error( "world was saved in the SQLite format" );
    }
    fs::remove_all( a.out );
    fs::create_directories( fs::path( a.out ).parent_path() );
    fs::copy( world_dir, a.out, fs::copy_options::recursive );
    std::printf( "{\"world\":\"%s\",\"seed\":%u,\"start\":\"%s\",\"out\":\"%s\"}\n",
                 a.world.c_str(), a.seed, a.start.c_str(), a.out.c_str() );
    return 0;
}

// FNV-1a over the end state: monsters, fields, items and the clock.
struct fingerprint {
    uint64_t h = 1469598103934665603ULL;
    void add( const std::string &s ) {
        for( unsigned char c : s ) {
            h = ( h ^ c ) * 1099511628211ULL;
        }
        h = ( h ^ 0xff ) * 1099511628211ULL;
    }
    void add( int64_t v ) {
        add( std::to_string( v ) );
    }
};

struct end_state {
    uint64_t hash = 0;
    int monsters = 0;
    int64_t fields = 0;
    int64_t items = 0;
    int64_t turn = 0;
};

end_state measure_end_state()
{
    end_state s;
    fingerprint fp;
    map &here = get_map();
    std::vector<std::tuple<std::string, int, int, int, int>> mons;
    for( monster &m : g->all_monsters() ) {
        const tripoint_abs_ms p = m.abs_pos();
        mons.emplace_back( m.type->id.str(), p.x(), p.y(), p.z(), m.get_hp() );
    }
    std::sort( mons.begin(), mons.end() );
    s.monsters = static_cast<int>( mons.size() );
    for( const auto &[id, x, y, z, hp] : mons ) {
        fp.add( id );
        fp.add( x );
        fp.add( y );
        fp.add( z );
        fp.add( hp );
    }
    for( int z = -OVERMAP_DEPTH; z <= OVERMAP_HEIGHT; ++z ) {
        for( const tripoint_bub_ms &p : here.points_on_zlevel( z ) ) {
            for( const auto &[type, entry] : here.field_at( p ) ) {
                ++s.fields;
                fp.add( type.id().str() );
                fp.add( entry.get_field_intensity() );
                fp.add( p.x() );
                fp.add( p.y() );
                fp.add( z );
            }
            const int64_t n = static_cast<int64_t>( here.i_at( p ).size() );
            if( n > 0 ) {
                s.items += n;
                fp.add( n );
            }
        }
    }
    fp.add( s.items );
    s.turn = to_turns<int64_t>( calendar::turn - calendar::turn_zero );
    fp.add( s.turn );
    s.hash = fp.h;
    return s;
}

template<typename K>
std::string json_counts( const std::map<K, int64_t> &counts, size_t limit )
{
    std::vector<std::pair<int64_t, K>> sorted;
    for( const auto &[k, n] : counts ) {
        sorted.emplace_back( -n, k );
    }
    std::sort( sorted.begin(), sorted.end() );
    std::string r = "{";
    for( size_t i = 0; i < sorted.size() && i < limit; ++i ) {
        std::ostringstream key;
        if constexpr( std::is_same_v<K, std::string> ) {
            key << sorted[i].second;
        } else {
            key << sorted[i].second.to_string();
        }
        r += ( i ? "," : "" ) + std::string( "\"" ) + key.str() + "\":" + std::to_string( -sorted[i].first );
    }
    return r + "}";
}

// What the Reality bubble holds: where the Dense area is, for the save's record
// and for picking field-dense spots.
std::string census()
{
    map &here = get_map();
    std::map<std::string, int64_t> mons_by_z, mons_by_type, fields_by_type, items_by_z;
    std::map<tripoint_abs_sm, int64_t> fields_by_submap;
    for( monster &m : g->all_monsters() ) {
        ++mons_by_z[std::to_string( m.abs_pos().z() )];
        ++mons_by_type[m.type->id.str()];
    }
    for( int z = -OVERMAP_DEPTH; z <= OVERMAP_HEIGHT; ++z ) {
        for( const tripoint_bub_ms &p : here.points_on_zlevel( z ) ) {
            for( const auto &[type, entry] : here.field_at( p ) ) {
                ++fields_by_type[type.id().str()];
                ++fields_by_submap[project_to<coords::sm>( bub_to_abs( p ) )];
            }
            const int64_t n = static_cast<int64_t>( here.i_at( p ).size() );
            if( n > 0 ) {
                items_by_z[std::to_string( z )] += n;
            }
        }
    }
    return "{\"player\":\"" + g->u.abs_pos().to_string() + "\",\"bubble_submaps\":" +
           std::to_string( here.getmapsize() ) + ",\"monsters_by_z\":" + json_counts( mons_by_z, 50 ) +
           ",\"monsters_by_type\":" + json_counts( mons_by_type, 20 ) +
           ",\"fields_by_type\":" + json_counts( fields_by_type, 50 ) +
           ",\"fields_by_submap\":" + json_counts( fields_by_submap, 12 ) +
           ",\"items_by_z\":" + json_counts( items_by_z, 50 ) + "}";
}

// Every tile of each bubble z-level that holds a field: what a field-dense soak
// layout is cut from.
void write_field_map( const std::string &path )
{
    map &here = get_map();
    std::ofstream out( path );
    out << "# x y z ter furn rad fields (absolute map squares; fields id:intensity:age_turns)\n";
    for( int z = -OVERMAP_DEPTH; z <= OVERMAP_HEIGHT; ++z ) {
        bool any = false;
        for( const tripoint_bub_ms &p : here.points_on_zlevel( z ) ) {
            if( here.field_at( p ).field_count() > 0 ) {
                any = true;
                break;
            }
        }
        if( !any ) {
            continue;
        }
        for( const tripoint_bub_ms &p : here.points_on_zlevel( z ) ) {
            std::string fields;
            for( const auto &[type, entry] : here.field_at( p ) ) {
                fields += ( fields.empty() ? "" : "," ) + type.id().str() + ":" +
                          std::to_string( entry.get_field_intensity() ) + ":" +
                          std::to_string( to_turns<int>( entry.get_field_age() ) );
            }
            const tripoint_abs_ms a = bub_to_abs( p );
            out << a.x() << ' ' << a.y() << ' ' << a.z() << ' ' << here.ter( p ).id().str() << ' '
                << here.furn( p ).id().str() << ' ' << here.get_radiation( p ) << ' '
                << ( fields.empty() ? "-" : fields ) << '\n';
        }
    }
}

int run( const args_t &a )
{
    const double t_start = monotonic_seconds();
    // Seeded before anything draws: BN's static distributions keep state between draws.
    rng_set_engine_seed( a.seed );
    init_headless( a.bn, a.user_dir );
    const fs::path src = a.save;
    const std::string world_name = src.filename().string();
    fs::copy( src, fs::path( PATH_INFO::savedir() ) / world_name, fs::copy_options::recursive );
    world_generator->set_active_world( nullptr );
    world_generator->init();
    WORLDINFO *info = world_generator->get_world( world_name );
    if( info == nullptr || info->world_saves.empty() ) {
        throw std::runtime_error( "no save in world " + world_name );
    }
    if( info->world_save_format != save_format::V1 ) {
        throw std::runtime_error( "the save is not in the plain-file world format" );
    }
    world_generator->set_active_world( info );
    load_world_content();
    const double t_content = monotonic_seconds();
    if( !g->load( info->world_saves.front() ) ) {
        throw std::runtime_error( "load failed" );
    }
    const int monsters_at_start = static_cast<int>( g->num_creatures() ) - 1;
    const std::string census_start = census();
    const double t_loop = monotonic_seconds();
    int turns_done = 0;
    for( ; turns_done < a.turns; ++turns_done ) {
        while( g->u.moves > 0 ) {
            character_funcs::do_pause( g->u );
        }
        if( g->do_turn() ) {
            break;
        }
        // A per-turn fingerprint, for finding the turn where two runs part ways.
        if( std::getenv( "TURN_BENCH_TRACE" ) != nullptr ) {
            std::fprintf( stderr, "trace %d %016" PRIx64 " %u act=%s\n", turns_done, measure_end_state().hash,
                          static_cast<unsigned>( rng_get_engine()() ),
                          g->u.activity ? g->u.activity->id().str().c_str() : "none" );
        }
    }
    const double t_end = monotonic_seconds();
    const end_state s = measure_end_state();

    std::ofstream out( a.out );
    char buf[1024];
    std::snprintf( buf, sizeof( buf ),
                   "{\"seed\":%u,\"turns\":%d,\"turns_requested\":%d,"
                   "\"content_seconds\":%.6f,\"load_seconds\":%.6f,\"loop_seconds\":%.6f,"
                   "\"turns_per_second\":%.6f,\"loop_start\":%.9f,\"loop_end\":%.9f,"
                   "\"monsters_at_start\":%d,\"monsters_at_end\":%d,\"fields_at_end\":%" PRId64 ","
                   "\"items_at_end\":%" PRId64 ",\"end_turn\":%" PRId64 ",\"fingerprint\":\"%016" PRIx64 "\","
                   "\"error_logged\":%s}\n",
                   a.seed, turns_done, a.turns, t_content - t_start, t_loop - t_content, t_end - t_loop,
                   turns_done / ( t_end - t_loop ), t_loop, t_end, monsters_at_start, s.monsters,
                   s.fields, s.items, s.turn, s.hash,
                   debug_has_error_been_observed() ? "true" : "false" );
    out << buf;
    std::fputs( buf, stdout );
    std::ofstream( a.out + ".census.json" ) << "{\"start\":" << census_start << ",\"end\":" << census()
                                            << "}\n";
    if( !a.field_map.empty() ) {
        write_field_map( a.field_map );
    }
    return turns_done == a.turns ? 0 : 3;
}

} // namespace

int main( int argc, char **argv )
{
    std::vector<std::string> args( argv + 1, argv + argc );
    int rc = 1;
    try {
        if( !args.empty() && args.front() == "create" ) {
            rc = create( parse_args( { args.begin() + 1, args.end() } ) );
        } else if( !args.empty() && args.front() == "run" ) {
            rc = run( parse_args( { args.begin() + 1, args.end() } ) );
        } else {
            std::fprintf( stderr, "usage: turn_bench create|run ... (see the header of turn_bench.cpp)\n" );
        }
    } catch( const std::exception &e ) {
        std::fprintf( stderr, "turn_bench: %s\n", e.what() );
        rc = 1;
    }
    // Skip static destructors (BN's Lua state teardown crashes at exit, as in the recorder).
    std::fflush( nullptr );
    std::_Exit( rc );
}
