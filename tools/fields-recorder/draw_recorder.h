#pragma once
// Recorder API (from the Fields spike, issue #14; replay units from issue #20).
//
// Implemented in rng_recording.cpp, the recording copy of BN's src/rng.cpp.
// The recorder program links that file in place of BN's rng.cpp.o, so every
// helper-level draw made by untouched BN code passes through here.
//
// Case file format: see CASE_FORMAT.md next to this file.

#include <cstdint>
#include <string>

namespace draw_recorder
{

// Open a case file and write its header line. `header_json` is a JSON object
// body (without braces) appended to the header, e.g. "\"case\":\"smoke\"".
// Recording starts immediately; the engine is NOT reseeded here.
void begin( const std::string &path, const std::string &header_json );
// The same, with the header's format version given (the Fields recorder's is
// "bn-draws/2"; the Monsters recorder writes its own).
void begin( const std::string &path, const std::string &header_json, const std::string &format );

// Called at the entry of every depth-0 helper while recording, before the
// draw gets its index, with the draw's pc (as in the case file) and the
// helper's name. The recorder program may open a replay unit from it; it
// must not draw. Survives begin() and end().
using draw_hook = void ( * )( uintptr_t pc, const char *fn );
void set_draw_hook( draw_hook hook );

// Write a marker line: {"k":"mark","label":...,<extra_json>}.
// Use it to segment a case (turn boundaries, rule boundaries, ...).
// While a replay unit is open, the line carries its "u".
void mark( const std::string &label, const std::string &extra_json = "" );

// Open a replay unit: write {"k":"unit","u":<n>,<key_json>} and tag every
// draw and mark that follows with "u":<n>, until the next enter_unit or
// leave_unit.
void enter_unit( const std::string &key_json );
void leave_unit();

// Pause/resume recording without closing the file (draws while paused are
// counted in the footer as "unrecorded").
void pause();
void resume();

// Write the footer line and close the file.
void end();

bool active();

} // namespace draw_recorder
