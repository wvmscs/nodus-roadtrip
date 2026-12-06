// SPDX-FileCopyrightText: 2026 William VITAL, FR (wvmscs)
// SPDX-License-Identifier: GPL-3.0-or-later
package org.nodusretis.roadtrip

/** Roadtrip's B2 node: the Rust library roadtrip_node (apps/roadtrip-android/node). */
object Node {
    init {
        System.loadLibrary("roadtrip_node")
    }

    /**
     * Starts the node in `dataDir` and serves `page`: « <address>\n<code> », or « !<why> ».
     * The node runs as long as the app's process; a second call gives the same answer.
     * Blocks until the node is up: never on the UI thread.
     */
    @JvmStatic
    external fun start(dataDir: String, page: String, nickname: String): String
}
