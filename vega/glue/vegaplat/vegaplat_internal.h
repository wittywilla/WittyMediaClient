// What vegaplat holds of the platform, for the app's other C++ files. Not part of the original vegaplat.
//
// The window exists from vp_window_create() to vp_video_quit(), and the instance from the start of the app: ask in
// between only. A window made on top of these has to be let go of before vp_video_quit().
//
// SPDX-License-Identifier: MIT
#ifndef VEGAPLAT_INTERNAL_H
#define VEGAPLAT_INTERNAL_H

#include <apmf/apmf_base.h>
#include <apmf/ptr.h>

#include <apmf/iface/com/amazon/kepler/graphics/IDisplayController.h>
#include <apmf/iface/com/amazon/kepler/graphics/IGraphicsModule.h>
#include <apmf/iface/com/amazon/kepler/graphics/IWindow.h>
#include <apmf/iface/com/amazon/kepler/runtime/IComponentInstance.h>

// Each is null when it isn't there.
apmf::Ptr<apmf::iface::com::amazon::kepler::graphics::IGraphicsModule> vp_internal_graphics();
apmf::Ptr<apmf::iface::com::amazon::kepler::graphics::IDisplayController> vp_internal_display();
apmf::Ptr<apmf::iface::com::amazon::kepler::graphics::IWindow> vp_internal_window();
apmf::Ptr<apmf::iface::com::amazon::kepler::runtime::IComponentInstance> vp_internal_instance();

#endif  // VEGAPLAT_INTERNAL_H
