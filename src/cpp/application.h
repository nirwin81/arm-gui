#pragma once

#include "rust/cxx.h"

void arm_gui_create_application(rust::Slice<const rust::String> args, rust::Str version);

int arm_gui_exec();

void arm_gui_destroy_application();
