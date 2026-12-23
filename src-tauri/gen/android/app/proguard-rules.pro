# Called from Rust only, which R8 does not see.
-keep, includedescriptorclasses class org.rustls.platformverifier.** { *; }
-keep class com.harmony.hubcontrol.MulticastPlugin { *; }
-keep class com.harmony.hubcontrol.SaveFilePlugin { *; }

# Called from the page only.
-keepclassmembers class com.harmony.hubcontrol.** {
    @android.webkit.JavascriptInterface <methods>;
}
