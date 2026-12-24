// Force every Kotlin stdlib artifact in the pinned Pkl checkout to the Kotlin
// version that checkout declares.
//
// Pkl 0.30.2 pins Gradle 9.1.0 and `kotlin = "2.2.20"`, but its version catalog
// also carries DYNAMIC ranges -- `kotlinxCoroutines = "1.+"`,
// `kotlinPoet = "1.6.+"`. A dynamic range resolves at build time, not at tag
// time, so the "pinned" checkout stopped being pinned the moment one of those
// ranges published a release built against a newer Kotlin. Measured failure:
// coroutines dragged `kotlin-stdlib` up to 2.4.10, Gradle's conflict resolution
// put it on the buildSrc compile classpath, and Gradle 9.1's embedded Kotlin 2.2
// compiler refused it -- "binary version of its metadata is 2.4.0, expected
// version is 2.2.0" -- failing `:buildSrc:compilePluginsBlocks`.
//
// The version arrives as a system property read from the checkout's OWN catalog
// by scripts/ensure-pkl-upstream.sh, so bumping `.pkl_upstream_tag` cannot leave
// a stale number here pinning a Kotlin the new tag never asked for. It is not
// read from `rootDir` here because buildSrc is a separate build with its own
// root, and the catalog lives only beside the outer one.
//
// Applied with `-I` and NOT written into the checkout: `target/upstream/pkl` is
// disposable, and an edit there would be erased by the next fetch while looking
// like part of upstream.
// `providers` is not in scope in an init script, so this reads the JVM property
// directly. Same value, one fewer Gradle abstraction that only exists on Project.
val pinned: String = System.getProperty("pkl.upstream.kotlinVersion")
    ?: throw GradleException(
        "pkl-upstream-pin-kotlin: -Dpkl.upstream.kotlinVersion was not set; " +
            "refusing to run unpinned"
    )

// The artifacts that ship Kotlin's own metadata format and must therefore match
// the compiler reading them. Enumerated by prefix rather than by forcing every
// `org.jetbrains.kotlin` module: the Gradle plugin and compiler-embeddable are
// already declared at the pinned version, and forcing a group wholesale would
// silently downgrade anything upstream deliberately floats.
//
// `kotlin-stdlib` alone was not enough -- measured: pinning it left
// `kotlin-metadata-jvm:2.4.10` on the classpath and the build failed identically.
// Pkl 0.30.2 asks for Shadow 9.+. Shadow 9.6.1 uses a publishing API
// absent from the checkout's Gradle 9.1.0 wrapper.
val pinFloatingShadow = gradle.gradleVersion == "9.1.0"

val pinnedPrefixes = listOf("kotlin-stdlib", "kotlin-reflect", "kotlin-metadata")

gradle.allprojects {
    configurations.all {
        resolutionStrategy.eachDependency {
            if (requested.group == "org.jetbrains.kotlin" &&
                pinnedPrefixes.any { requested.name.startsWith(it) }
            ) {
                useVersion(pinned)
                because("the pinned Pkl checkout declares Kotlin $pinned")
            } else if (
                pinFloatingShadow &&
                requested.group == "com.gradleup.shadow" &&
                requested.name == "com.gradleup.shadow.gradle.plugin" &&
                requested.version == "9.+"
            ) {
                useVersion("9.1.0")
                because("Pkl 0.30.2 uses the Gradle 9.1.0 wrapper")
            }
        }
    }
}
