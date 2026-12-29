//! Writes the same words in many scripts, for checking the letters by eye: scripts <out.png>
fn main() {
    let l = [("Tamil Sangam MN", "என் சேனலுக்கு மீண்டும் வரவேற்கிறேன் நாம் போகலாம்"), ("Kohinoor Devanagari", "मेरे चैनल पर आपका स्वागत है दोस्तों किताब"), ("Kohinoor Telugu", "నా ఛానెల్‌కు తిరిగి స్వాగతం మిత్రులారా"), ("Malayalam Sangam MN", "എന്റെ ചാനലിലേക്ക് സ്വാഗതം സുഹൃത്തുക്കളേ പോകാം"), ("Noto Sans Kannada", "ನನ್ನ ಚಾನಲ್‌ಗೆ ಮರಳಿ ಸ್ವಾಗತ ಸ್ನೇಹಿತರೇ"), ("Kohinoor Bangla", "আমার চ্যানেলে আবার স্বাগতম বন্ধুরা কেমন আছো"), ("Kohinoor Gujarati", "મારા ચેનલ પર તમારું સ્વાગત છે મિત્રો"), ("Gurmukhi MN", "ਮੇਰੇ ਚੈਨਲ ਵਿੱਚ ਤੁਹਾਡਾ ਸਵਾਗਤ ਹੈ ਦੋਸਤੋ"), ("Noto Sans Oriya", "ମୋ ଚ୍ୟାନେଲକୁ ସ୍ୱାଗତ ବନ୍ଧୁମାନେ"), ("Sinhala Sangam MN", "මගේ චැනලයට සාදරයෙන් පිළිගනිමු"), ("Noto Nastaliq Urdu", "میرے چینل پر خوش آمدید دوستو"), ("Geeza Pro", "مرحبا بكم في قناتي"), ("Thonburi", "ยินดีต้อนรับสู่ช่องของฉันนะ"), ("Khmer Sangam MN", "សូមស្វាគមន៍មកកាន់ឆានែល"), ("Helvetica Neue", "Welcome back to my channel, café")];
    let mut y = 70;
    let mut s = String::from(r##"<svg xmlns="http://www.w3.org/2000/svg" width="1100" height="1010"><rect width="1100" height="1010" fill="#222"/>"##);
    for (f, w) in l { s += &format!(r##"<text x="30" y="{y}" fill="#fff" font-family="{f}" font-size="40">{w}</text>"##); y += 64; }
    let r = keo_render::vector::raster(&(s + "</svg>"), 1100, 1010).unwrap();
    std::fs::write(std::env::args().nth(1).unwrap(), keo_render::png(&r.data, r.w, r.h).unwrap()).unwrap();
}
