//! Lokales Diktat und wahlweise GPT-Transcribe im Dialog. Wortzeiten bleiben lokal.
pub(crate) mod verbindung;
use std::{
    io::{BufRead, BufReader, Read, Write},
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    time::{Duration, Instant},
};
// Isolierter Adapter für den lokal vorhandenen Faster-Whisper-Inferenzdienst.
// Nur Audiodaten vom Standardinput, keine Projektinhalte und kein Text als Programm.
const WHISPER: &str = r#"
import io,sys,wave,json,re,difflib
sys.path.insert(0,sys.argv[1])
import numpy as np
from faster_whisper import WhisperModel
class DialogModel(WhisperModel):
    # Nur die identische akustische Eingabe eines Satzes wiederverwenden.
    # Die drei Textdekodierungen behalten eigene Prompts und Suchbreiten.
    cached=None
    window=None
    def encode(self,features):
        original=features
        if self.window and features.shape[-1]>self.window:
            features=features[...,:self.window].copy()
        if self.cached is not None and np.array_equal(self.cached[0],features):
            return self.cached[1]
        try:
            result=super().encode(features)
        except (ValueError,RuntimeError):
            # Ältere lokale Engines benötigen das volle 30-s-Fenster.
            if features is original: raise
            features=original
            result=super().encode(original)
        self.cached=(features.copy(),result)
        return result

def window_size(samples,minimum):
    # 16 kHz, eine Sekunde Reserve, auf volle zwei Sekunden aufrunden.
    # Nur die aufgefüllte Stille nach dem gesamten Satz entfällt.
    return min(3000,max(minimum,((samples+16000+31999)//32000)*200))

turbo=sys.argv[5:]==['turbo']
from pathlib import Path
tiny=Path.home()/'.cache/huggingface/hub/models--Systran--faster-whisper-tiny/snapshots/d90ca5fe260221311c53c58e660288d3deb8d356'
fast=None
if turbo and sys.argv[3]=='de' and sys.argv[4]=='dialog' and (tiny/'model.bin').is_file():
    try: fast=DialogModel(str(tiny),device='cpu',compute_type='int8',cpu_threads=4,local_files_only=True)
    except Exception: pass
model=None
vocab=('Architektur. Grundriss, Innenwand, Außenwand, Fenster, Tür, Bezugslinie, Wandaufbau, Decke, Material.' if sys.argv[3]=='de' else 'Architettura. Pianta, parete interna, parete esterna, finestra, porta, asse, solaio, materiale.')
small=turbo or sys.argv[5:]==['small']
if small:
    vocab+=(' Leitung umlegen. Umleitung zurück.' if sys.argv[3]=='de' else ' Sposta la linea. Devia la linea. Annulla la deviazione numero.')
furniture_words='schrank kleiderschrank möbel regal bücherregal sideboard kommode armadio mobile libreria cassettiera sofa sessel stuhl hocker tisch schreibtisch couchtisch bett bank divano poltrona sedia sgabello tavolo tavolino scrivania letto panca schublade regalboden fachboden cassetto ripiano'.split()
def pointing_at_cabinet(phrase):
    part=re.match(r'^(?:bitte |per favore )?(?:(?:kopiere|dupliziere|entferne|lösche) diese[n]? |(?:copia|duplica|elimina|rimuovi) questo )(schublade|regalboden|fachboden|cassetto|ripiano)\b',phrase)
    if part: return part
    return re.match(r'^(?:bitte |per favore )?(?:verschiebe |schiebe |drehe |dreh |sposta |ruota )?(?:diese[rnms]?|quest[oa]) ('+'|'.join(furniture_words)+r')\b',phrase)
def pointer_word(token,phrase):
    if token in furniture_words:
        match=pointing_at_cabinet(phrase)
        return match and match.group(1)==token
    if token in ('wand','mauer','parete','muro','tür','fenster','porta','finestra'):
        return True
    if token=='hier':
        return 'mit der hier' in phrase or 'mit dieser hier' in phrase
    if token=='qui':
        return 'questa qui' in phrase or 'questo qui' in phrase
    return False

def decode(source,beam,prompt=None,marks=None,engine=None,plain=False):
    global model
    if engine is None:
        # Erst bei Bedarf laden. Zum Vorbereiten und für bestätigte kurze
        # Zeigebefehle muss kein großes Modell in den Arbeitsspeicher.
        if model is None:
            model=DialogModel(sys.argv[2],device='cpu',compute_type='int8',cpu_threads=5 if turbo else 3,local_files_only=True)
        engine=model
    pieces,_=engine.transcribe(source,language=sys.argv[3],beam_size=beam,condition_on_previous_text=False,temperature=0.0,word_timestamps=marks is not None,initial_prompt=prompt,without_timestamps=plain)
    lines=[]
    timed=[]
    for s in pieces:
        if s.no_speech_prob>=0.7: continue
        lines.append(s.text.strip())
        if marks is not None:
            timed.extend(s.words or [])
    line=' '.join(lines).strip()
    if marks is not None:
        phrase=words(line)
        for w in timed:
            if pointer_word(words(w.word),phrase):
                marks.append(max(0,round((w.start+w.end)*500)-(100 if small else 0)))
    return line

def measures(text):
    units={'millimeter':'mm','millimetern':'mm','millimetri':'mm','millimetro':'mm',
           'zentimeter':'cm','zentimetern':'cm','centimetri':'cm','centimetro':'cm',
           'meter':'m','metern':'m','metri':'m','metro':'m'}
    numbers={'zehn':'10','dieci':'10','zwanzig':'20','venti':'20','fünfundzwanzig':'25','venticinque':'25',
             'dreißig':'30','trenta':'30','vierzig':'40','quaranta':'40','fünfzig':'50','cinquanta':'50',
             'sechzig':'60','sessanta':'60','siebzig':'70','settanta':'70','achtzig':'80','ottanta':'80',
             'neunzig':'90','novanta':'90','hundert':'100','cento':'100'}
    if pointing_at_cabinet(words(text)):
        for names in ('null eins zwei drei vier fünf sechs sieben acht neun zehn elf zwölf',
                      'zero uno due tre quattro cinque sei sette otto nove dieci undici dodici'):
            numbers.update({w:str(i) for i,w in enumerate(names.split())})
    result=[]
    for token in re.findall(r'[+-]?\d+(?:[.,]\d+)?|[^\W\d_]+',text.casefold()):
        if token[-1].isdigit():
            result.append(token.replace(',','.'))
        elif token in numbers:
            result.append(numbers[token])
        elif token in units or token in ('cm','mm','m'):
            result.append(units.get(token,token))
    return result

def supported(terms,line,check):
    # Ein Fachwort darf die Lautfolge korrigieren. Frei ergänzte Wortlisten
    # ohne hinreichende Übereinstimmung mit beiden Basisläufen zurückweisen.
    def plain(s): return ''.join(re.findall(r'\w+',s.casefold()))
    proposed=plain(terms)
    if not proposed: return False
    return any(difflib.SequenceMatcher(None,plain(s),proposed,autojunk=False).ratio()>=0.55
               for s in (line,check))

def words(text):
    return ' '.join(re.findall(r'\w+',text.casefold()))

# Optionaler zweiter lokaler Erkenner. Kein Modellbezug im Dialog.
review_dir=Path(sys.argv[2]).with_name('Whisper-small')
review=None
can_review=(turbo and sys.argv[4]=='dialog' and
    all((review_dir/name).is_file() for name in ('config.json','model.bin','tokenizer.json','vocabulary.txt')))
joins=('mit dieser wand verbinden','diese wand mit dieser wand verbinden',
       'verbinde diese wand mit dieser wand','verbinden diese wand mit dieser wand',
       'diese wand mit der wand verbinden')
italian_points=('questa parete','questo muro','collegala con questa parete','unisci a questa parete',
    'collega questa parete con questa parete','unisci questa parete a questa parete',
    'collega questo muro con questo muro','quanto è lunga questa parete','quanto è spessa questa parete',
    'quanto è alta questa parete','quanto è larga questa porta','quanto è alta questa porta',
    'quanto è larga questa finestra','quanto è alta questa finestra')

def review_point(source,candidate=None,times=None,prompt=None):
    global review,can_review
    if not can_review: return None
    try:
        if review is None:
            review=DialogModel(str(review_dir),device='cpu',compute_type='int8',cpu_threads=5,local_files_only=True)
        # Bei einer regulären Gegenprobe bleibt der Wortschatz offen.
        marks=[]
        line=decode(source,3,prompt,marks,review)
        phrase=words(line)
        if candidate is not None:
            if phrase!=candidate or '?' in line: return None
            if len(times)!=len(marks) or any(abs(a-b)>200 for a,b in zip(times,marks)): return None
        elif phrase not in italian_points: return None
        count=sum(w in ('wand','parete','muro','porta','finestra') for w in phrase.split())
        if not count or len(marks)!=count or (count==2 and marks[1]<=marks[0]): return None
        plain=decode(source,1,prompt,engine=review)
        if words(plain)!=phrase: return None
        if '?' in line+plain and not phrase.startswith('quanto '): return None
        return json.dumps([line,None,False,marks],ensure_ascii=False).encode('utf-8')
    except Exception:
        review=None
        can_review=False
        return None
    finally:
        if review is not None: review.cached=None

def recover_pair(source,quick,times,line,check):
    # Nur bei verlorenem Zeigebezug. Keine Lautersetzung. Die beiden
    # neutralen Turbo-Lesungen müssen das Verb und die Satzform bestätigen.
    def reject():
        return json.dumps([line[:160],quick[:160],True,[]],ensure_ascii=False).encode('utf-8')
    if not can_review or '?' in quick+line+check or words(line)!=words(check): return reject()
    if not words(quick).endswith('binden'): return reject()
    if not re.fullmatch(r'([a-zäöü]+(?: [a-zäöü]+)?) mit \1 verbinden',words(line)): return reject()
    if re.search(r'\b(nicht|kein\w*|nein|ohne)\b',(line+ ' '+check).casefold()): return reject()
    # Beide ungestützten Tiny-Lesungen müssen dieselben zwei Wände
    # enthalten. Die letzte Silbe allein genügt niemals als Befehl.
    for beam in (3,1):
        raw=decode(source,beam,engine=fast)
        if '?' in raw or words(raw)!=words(quick): return reject()
    # Erst jetzt das vollständige Kommando mit Small gegenprüfen, inklusive
    # beider Wortzeiten. Keine Ausgabe aus zusammengesetzten Textstücken.
    return review_point(source, 'diese wand mit dieser wand verbinden', times,
                        'Wand, verbinden, Innenwand, Fenster, Tür.') or reject()

def normalize(data):
    with wave.open(io.BytesIO(data), 'rb') as wav:
        if wav.getsampwidth()!=2 or wav.getnchannels()!=1:
            raise ValueError('16-bit mono PCM required')
        source=np.frombuffer(wav.readframes(wav.getnframes()),dtype='<i2').astype(np.float32)/32768.0
        rate=wav.getframerate()
        if rate!=16000:
            source=np.interp(np.arange(0,len(source),rate/16000.0),np.arange(len(source)),source).astype(np.float32)
    source-=np.mean(source)
    peak=np.max(np.abs(source))
    if peak>0.001: source*=min(12.,0.85/peak)
    if small:
        source=np.pad(source,(1600,4800))
    return source

cabinet_enabled=False
def cabinet_trial(source,data):
    # Nur lokaler Dialog mit installiertem Zweitmodell. Für Ablehnungen bleibt
    # das vollständige Signal für den regulären Pfad samt Wortzeiten erhalten.
    if not cabinet_enabled or not can_review or not 6400<=len(source)<=160000: return None
    if warming is not None: warming.join()
    try:
        load_review()
        review.window=window_size(len(source),800)
        neutral=decode(source,3,engine=review,plain=True)
        phrase=words(neutral)
        # Die neutrale Lesung darf nur die zweite Prüfung auslösen.
        # Zwei Fachlesungen und die Wortzeit beziehen sich auf das Originalaudio.
        phrase=re.sub(r'^((?:bitte )?diese[rnm] )schank\b',r'\1schrank',phrase)
        pointed=pointing_at_cabinet(phrase)
        if not pointed and not re.match(r'^(?:bitte |per favore )?(?:schr?ank|regal|kleiderschrank|kommode|sideboard|bücherregal|armadio|libreria|cassettiera|mobile|annulla modifica mobile|(?:und )?in dieser|(?:e )?in questa|(?:den|die|il|la) \w+ (?:regalboden|fachboden|fuge|ripiano|fuga))\b',phrase):
            return None
        if '?' in neutral or sum(1 for w in phrase.split() if pointer_word(w,phrase))!=int(bool(pointed)): return None
        if sys.argv[3]=='de':
            vocab='Möbelplanung. Kleiderschrank im Schlafzimmer, Schrank mit Regalböden, Spalte mit Schubladen und Anschlag.'
            if 'in dieser' in phrase: vocab='Einrichtung. Schrank. Spalte. Regalböden. Anschlag. Schubladen.'
            other=vocab
            if pointed and pointed.group(1) in ('schublade','regalboden','fachboden'):
                vocab='Schublade, Auszugsweg, Griffhöhe, Griffposition, Rücksprung, Regalboden.'
                other='Möbel. Fachboden und Rücksprung. Knopf und Griff. Auszugsweg in Prozent.'
        else:
            vocab='Mobili, armadio, camera, colonna, cerniera, ripiani, cassetti.'
            other='Arredamento. Armadio, camera, colonna, cerniera, ripiani, cassetti.'
        candidate=decode(source,2,vocab,engine=review,plain=True)
        check=decode(source,3,other,engine=review,plain=True) if words(candidate)!=phrase else neutral
    except Exception:
        return None
    finally:
        if review is not None:
            review.cached=None
            review.window=None
    trial=json.dumps([neutral,candidate,check],ensure_ascii=False).encode('utf-8')
    if len(trial)>6000: return None
    sys.stdout.buffer.write(b'cabinet '+trial+b'\n')
    sys.stdout.buffer.flush()
    if sys.stdin.buffer.read(1)==b'Y':
        try:
            times=locate(data,candidate) if pointed else []
        except Exception:
            return None
        if pointed and len(times)!=1: return None
        return json.dumps([candidate,None,False,times],ensure_ascii=False).encode('utf-8')
    return None

def recognize(data):
    source=normalize(data)
    marks=[]
    trial=cabinet_trial(source,data)
    if trial is not None: return trial
    if sys.argv[3]=='it' and len(source)<80000:
        answer=review_point(source)
        if answer is not None: return answer
    pair=None
    if fast is not None and len(source)<96000:
        quick=decode(source,3,'Wand, verbinden, Innenwand, Fenster, Tür.',marks,fast)
        phrase=words(quick)
        if len(marks)==2 and re.fullmatch(r'diese wand mit dieser wand [a-zäöü]+',phrase):
            pair=(quick,marks.copy())
        # Bei übereinstimmender Verneinung kann die laufende Zeigefolge
        # sofort abgebrochen werden. Ein Widerspruch bleibt bei Turbo.
        if phrase in ('diese wand nicht mit dieser wand verbinden',
                      'diese wand mit dieser wand nicht verbinden',
                      'mit dieser wand nicht verbinden'):
            plain=decode(source,1,engine=fast)
            if 'nicht' in words(plain).split():
                return json.dumps([quick,None,False,marks],ensure_ascii=False).encode('utf-8')
        # Nur lesende Fragen. Kein Ändern oder Umdeuten des Transkripts.
        if len(marks)==1 and phrase in (
            'wie lang ist diese wand','wie lang ist dieser wand','wie hoch ist diese wand',
            'wie dick ist diese wand','wie stark ist diese wand','ist diese wand tragend',
            'wie breit ist diese tür','wie hoch ist diese tür',
            'wie breit ist dieses fenster','wie hoch ist dieses fenster'):
            if words(decode(source,1,engine=fast))==phrase:
                return json.dumps([quick,None,False,marks],ensure_ascii=False).encode('utf-8')
        if '?' not in quick and phrase in ('diese wand','dieser wand')+joins:
            plain=decode(source,1,engine=fast)
            # Für eine Modelländerung müssen auch Verb und Wortfolge
            # vollständig übereinstimmen. Ähnlichkeit allein genügt nicht.
            if '?' not in plain and words(plain)==phrase:
                return json.dumps([quick,None,False,marks],ensure_ascii=False).encode('utf-8')
            if phrase in joins and not re.search(r'\b(nicht|nichts|kein\w*|nein|ohne)\b|\?',plain.casefold()):
                answer=review_point(source,phrase,marks)
                if answer is not None: return answer
            if (phrase in ('diese wand','dieser wand') and len(marks)==1
                and not re.search(r'\b(nicht|kein\w*|nein|ohne)\b|\?',plain.casefold())):
                focus=decode(source,3,'Grundriss und Architektur. Wand, Tür, Fenster, Decke.',engine=fast)
                if '?' not in focus and words(focus) in ('diese wand','dieser wand'):
                    return json.dumps([quick,None,False,marks],ensure_ascii=False).encode('utf-8')
        marks.clear()
    line=decode(source,2 if turbo else 4,marks=marks if sys.argv[4]=='dialog' else None)
    other=None
    uncertain=False
    def neg(s):
        return re.findall(r'\b(?:nicht|nichts|nein|kein\w*|ohne|non|no|senza|nessun\w*)\b',s.casefold())
    if sys.argv[4]=='dialog' and line:
        check=decode(source,1)
        if pair and not marks:
            return recover_pair(source,*pair,line,check)
        if measures(line)!=measures(check):
            other=check[:160]
            line=line[:160]
        elif (not check or neg(line)!=neg(check)
              or (re.search(r'\b(verbinde[n]?|collega[lr]?a?|unisci)\b',line.casefold())
                  and (words(line)!=words(check) or '?' in check))):
            uncertain=True
            other=check[:160]
            line=line[:160]
        elif sys.argv[3]=='it' and ' in atterrizio ' in line.casefold():
            # Keine pauschale Textersetzung. Nur die bekannte Fehlhörung im
            # Wandkontext mit zwei zusätzlichen akustischen Lesungen auflösen.
            expected=re.sub(r'\bin atterrizio\b','in laterizio',line,flags=re.I)
            prompts=('Parete interna portante in laterizio o cemento armato. Parete esterna in legno.',
                     'Parete in calcestruzzo, parete interna portante in laterizio, parete in legno.')
            def canonical(text):
                return re.sub(r'\bcentimetri\b','cm',text.casefold())
            if ('parete' in line.casefold() and line.casefold().count(' in atterrizio ')==1
                and canonical(check)==canonical(line)
                and all(canonical(decode(source,2,p))==canonical(expected) for p in prompts)):
                line=expected
            else:
                uncertain=True
                other=check[:160]
        elif not turbo and not marks:
            # Das Fachvokabular darf keine Maße oder Verneinungen überschreiben.
            terms=decode(source,4,vocab)
            if terms and measures(terms)==measures(line) and neg(terms)==neg(line):
                if supported(terms,line,check):
                    line=terms
                else:
                    uncertain=True
                    other=terms[:160]
                    line=line[:160]
    return json.dumps([line[:800],other,uncertain,marks],ensure_ascii=False).encode('utf-8')

warming=None
def load_review():
    global review
    if review is None:
        review=DialogModel(str(review_dir if can_review else sys.argv[2]),
                           device='cpu',compute_type='int8',cpu_threads=5,local_files_only=True)

def confirm_join(data,line):
    # Keine Vorgabe des Verbs aus dem Cloud-Transkript. Die Gegenprobe
    # darf ausschließlich widersprechen, niemals einen Auftrag erzeugen.
    source=normalize(data)
    if not 1600<=len(source)<=26*16000: return False
    if warming is not None: warming.join()
    load_review()
    review.window=window_size(len(source),1200)
    try:
        check=decode(source,3,'Architektur. Grundriss mit Türen, Fenstern und Wandanschluss. Tür mittig setzen.',engine=review)
    finally:
        review.window=None
        review.cached=None
    if '?' in check or re.search(r'\b(nicht|kein\w*|nein|ohne|statt|verhinder\w*)\b',words(check)):
        return False
    # Exakte Übereinstimmung der Verbindungsanweisung. Das Zentrieren
    # wird separat durch CAD geprüft und muss ebenfalls hörbar sein.
    def parts(s):
        return ' '.join(w for w in words(s).split() if w!='bitte').partition(' und ')
    a,_,tail=parts(line)
    b,_,other=parts(check)
    if not a or a!=b: return False
    if not tail: return not other
    if tail==other: return True
    # Im Folgesatz nur einen abweichenden Anlaut des Verbs tolerieren,
    # falls Objekt und Position wortgleich sind. Kein Ersetzen im Text.
    return (tail.startswith('setze die tür ') and len(other)==len(tail)
            and tail[1:]==other[1:])

def locate(data,line):
    global fast
    from faster_whisper.tokenizer import Tokenizer
    from faster_whisper.audio import pad_or_trim
    if fast is None and (tiny/'model.bin').is_file():
        fast=DialogModel(str(tiny),device='cpu',compute_type='int8',cpu_threads=4,local_files_only=True)
    engine=fast
    if engine is None:
        engine=DialogModel(sys.argv[2],device='cpu',compute_type='int8',cpu_threads=4,local_files_only=True)
        fast=engine
    with wave.open(io.BytesIO(data),'rb') as wav:
        if wav.getsampwidth()!=2 or wav.getnchannels()!=1: return []
        source=np.frombuffer(wav.readframes(wav.getnframes()),dtype='<i2').astype(np.float32)/32768.
        rate=wav.getframerate()
        if rate!=16000:
            source=np.interp(np.arange(0,len(source),rate/16000.),np.arange(len(source)),source).astype(np.float32)
    if len(source)>25*16000 or len(source)<1600: return []
    tokenizer=Tokenizer(engine.hf_tokenizer,True,task='transcribe',language=sys.argv[3])
    tokens=tokenizer.encode(' '+line.strip())
    if not tokens or len(tokens)>400: return []
    features=engine.feature_extractor(np.pad(source,(1600,4800)))
    frames=(len(source)+6400)//160
    part=pad_or_trim(features[:,:frames])
    engine.window=window_size(len(source)+6400,800)
    try:
        aligned=engine.find_alignment(tokenizer,[tokens],engine.encode(part),frames)[0]
    finally:
        engine.window=None
    marks=[]
    phrase=words(line)
    for w in aligned:
        if pointer_word(words(w['word']),phrase):
            if not 0.02<=w['end']-w['start']<=1.6: return []
            t=round((w['start']+w['end'])*500)-100
            if t<0 or t*16>len(source) or (marks and t<=marks[-1]): return []
            marks.append(t)
    return marks

sys.stdout.buffer.write(b'ready\n')
sys.stdout.buffer.flush()
while True:
    header=sys.stdin.buffer.read(4)
    if not header: break
    if header in (b'WARM',b'FURN'):
        cabinet_enabled=header==b'FURN'
        if can_review and warming is None:
            import threading
            warming=threading.Thread(target=load_review,daemon=True)
            warming.start()
        continue
    size=int.from_bytes(header,'little')
    if len(header)!=4 or not 44<size<=2000000: raise ValueError('frame')
    data=sys.stdin.buffer.read(size)
    if len(data)!=size: raise EOFError()
    try:
        if data[:4] in (b'TIME',b'JOIN'):
            size=int.from_bytes(data[4:8],'little')
            line=data[8:8+size].decode('utf-8')
            try:
                audio=data[8+size:]
                agreed=data[:4]!=b'JOIN' or confirm_join(audio,line)
                if agreed and data[:4]==b'JOIN':
                    sys.stdout.buffer.write(b'align\n')
                    sys.stdout.buffer.flush()
                times=locate(audio,line) if agreed else []
            except Exception: times=[]
            finally: del audio
            reply=json.dumps([line,None,False,times],ensure_ascii=False).encode('utf-8')
            del line,times
        else:
            reply=recognize(data)
    finally:
        if model is not None: model.cached=None
        if fast is not None: fast.cached=None
        del data
    sys.stdout.buffer.write(reply+b'\n')
    sys.stdout.buffer.flush()
"#;

fn files() -> Result<(PathBuf, PathBuf, PathBuf), String> {
    let home = PathBuf::from(std::env::var_os("USERPROFILE").ok_or("Benutzerprofil fehlt.")?);
    let py = std::env::var_os("KIONOV_WHISPER_PYTHON")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            home.join("AppData/Roaming/uv/python/cpython-3.12-windows-x86_64-none/python.exe")
        });
    let libs = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|p| p.join("Lokal/Sprache")))
        .filter(|p| p.is_dir())
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("Lokal/Sprache"));
    #[cfg(test)]
    let libs = if libs.is_dir() {
        libs
    } else {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/debug/Lokal/Sprache")
    };
    let model = std::env::var_os("KIONOV_WHISPER_MODELL")
        .map(PathBuf::from)
        .or_else(|| {
            // Cargo legt die Testdatei unter build/.../out ab. Verwende
            // für die Probe dieselben installierten Modelle wie im CAD.
            let root = std::env::current_exe().ok()?.parent()?.join("Lokal");
            #[cfg(test)]
            let root = if root.is_dir() { root } else {
                PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/debug/Lokal")
            };
            let turbo=root.join("Whisper-turbo");
            if turbo.join("model.bin").is_file() {return Some(turbo)}
            let small=root.join("Whisper-small");
            small.is_dir().then_some(small)
        })
        .unwrap_or_else(||home.join(".cache/huggingface/hub/models--Systran--faster-whisper-tiny/snapshots/d90ca5fe260221311c53c58e660288d3deb8d356"));
    if small_profile(&model) && !["config.json", "tokenizer.json", "vocabulary.txt", "model.bin"]
        .iter().all(|f| model.join(f).is_file()) {
        return Err("Whisper Small ist unvollständig. Sprachmodell.ps1 erneut ausführen.".into());
    }
    if !py.is_file() || !libs.join("faster_whisper").is_dir() || !model.join("model.bin").is_file()
    {
        return Err("Offline-Diktat nicht verfügbar. Lokales Modell oder Laufzeit fehlt.".into());
    }
    Ok((py, libs, model))
}
fn small_profile(model: &std::path::Path) -> bool {
    model.file_name().is_some_and(|n| n == "Whisper-small")
}
pub fn transkript(wav: Vec<u8>) -> Result<String, String> {
    transkript_mit_sprache(wav, false)
}
pub fn transkript_mit_sprache(wav: Vec<u8>, italian: bool) -> Result<String, String> {
    Session::start(italian, false)?.hear(wav, &AtomicBool::new(false))
}

#[cfg(all(test, windows))]
pub fn dialog(wav: Vec<u8>, italian: bool) -> Result<String, String> {
    Session::start(italian, true)?.hear(wav, &AtomicBool::new(false))
}

/// Einmalige Übergabe an den Erkennungsthread. Weder Prozessstart noch
/// Prozessende blockieren die Oberfläche. Ohne Abruf läuft der Vorrat ab.
struct Standby<T>(mpsc::SyncSender<mpsc::SyncSender<T>>);

impl<T: Send + 'static> Standby<T> {
    fn spawn(ttl: Duration, prepare: impl FnOnce() -> Option<T> + Send + 'static) -> Option<Self> {
        let (request, wait) = mpsc::sync_channel::<mpsc::SyncSender<T>>(1);
        std::thread::Builder::new()
            .name("Sprachmodell vorbereiten".into())
            .spawn(move || {
                if let Some(value) = prepare() {
                    if let Ok(receiver) = wait.recv_timeout(ttl) {
                        let _ = receiver.send(value);
                    }
                }
            })
            .ok()?;
        Some(Self(request))
    }

    fn take(self) -> Option<T> {
        let (give, receive) = mpsc::sync_channel(1);
        self.0.send(give).ok()?;
        receive.recv().ok()
    }
}

#[derive(Default)]
pub(crate) struct Preparation {
    cabinets:bool,
    language: Option<bool>,
    standby: Option<Standby<Session>>,
}

impl Preparation {
    pub(crate) fn for_book(mut self,book:&crate::detail::Book)->Self{
        self.cabinets=book.volumes.furniture.iter().any(crate::moebel::Piece::library_item);
        self
    }
    pub(crate) fn claim(&mut self, italian: bool) -> Self {
        // Nach Mikrofon-Stopp nicht sofort wieder im selben Dialog laden.
        let claimed = std::mem::take(self);
        self.language = Some(italian);
        claimed
    }

    pub(crate) fn prepare(&mut self, italian: bool) {
        if self.language != Some(italian) {
            self.language = Some(italian);
            self.standby = Standby::spawn(Duration::from_secs(90), move || {
                Session::start(italian, true).ok()
            });
        }
    }

    // Nur im Erkennungsthread aufrufen. Der Eingang zeichnet bereits auf.
    pub(crate) fn activate(self, italian: bool) -> Result<Session, String> {
        if self.language == Some(italian) {
            if let Some(mut s) = self.standby.and_then(Standby::take) {
                if matches!(s.child.try_wait(), Ok(None)) {
                    return Ok(s);
                }
            }
        }
        Session::start(italian, true)
    }
}

pub(crate) struct Session {
    #[cfg(test)]
    pub(crate) ready: mpsc::Receiver<()>,
    pub(crate) marks: Vec<u32>,
    child: std::process::Child,
    audio: mpsc::SyncSender<Vec<u8>>,
    replies: mpsc::Receiver<Vec<u8>>,
    italian: bool,
    dialog: bool,
    pub(crate) failed: bool,
}
impl Drop for Session {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

impl Session {
    pub(crate) fn start(italian: bool, dialog: bool) -> Result<Self, String> {
        let (py, libs, model) = files()?;
        let mut cmd = Command::new(py);
        cmd.args(["-I", "-B", "-S", "-c", WHISPER])
            .arg(libs)
            .arg(&model)
            .arg(if italian { "it" } else { "de" })
            .arg(if dialog { "dialog" } else { "single" })
            .arg(if model.ends_with("Whisper-turbo") { "turbo" } else if small_profile(&model) { "small" } else { "default" })
            .env_remove("OPENAI_API_KEY")
            .env("HF_HUB_OFFLINE", "1")
            .env("HF_HUB_DISABLE_TELEMETRY", "1")
            .env("TRANSFORMERS_OFFLINE", "1")
            .env("OMP_NUM_THREADS", "3")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("Lokales Diktat konnte nicht starten. {e}"))?;
        let mut stream = child.stdin.take().ok_or("Keine Audioeingabe.")?;
        let mut reader = BufReader::new(child.stdout.take().ok_or("Keine Textausgabe.")?);
        // Platz für das einmalige Vorladen und den ersten fertigen Satz.
        let (audio, input) = mpsc::sync_channel::<Vec<u8>>(2);
        let (out, replies) = mpsc::sync_channel(1);
        #[cfg(test)]
        let (notify, ready) = mpsc::sync_channel(1);
        // Nur dieser Thread berührt die Pipes. Das Zeitlimit umfasst auch blockierte Schreibzugriffe.
        std::thread::spawn(move || {
            let mut hello = [0; 6];
            if reader.read_exact(&mut hello).is_err() || &hello != b"ready\n" {
                return;
            }
            #[cfg(test)]
            let _ = notify.send(());
            while let Ok(wav) = input.recv() {
                if wav.is_empty() || wav==b"FURN" {
                    let header=if wav.is_empty(){b"WARM"}else{b"FURN"};
                    if stream.write_all(header).is_err() || stream.flush().is_err() { return; }
                    continue;
                }
                if stream.write_all(&(wav.len() as u32).to_le_bytes()).is_err()
                    || stream.write_all(&wav).is_err()
                    || stream.flush().is_err()
                {
                    break;
                }
                let mut can_align = wav.starts_with(b"JOIN");
                loop {
                    let mut line = Vec::new();
                    if reader.by_ref().take(16384).read_until(b'\n', &mut line).is_err()
                        || !line.ends_with(b"\n") { return; }
                    if let Some(trial)=line.strip_prefix(b"cabinet ") {
                        let confirmed=dialog && serde_json::from_slice::<[String;3]>(trial)
                            .is_ok_and(|samples|crate::moebel::schrank::fast_command(samples,italian));
                        #[cfg(test)]
                        println!("Schrankdialog · kurze Lesung bestätigt = {confirmed}");
                        if stream.write_all(if confirmed{b"Y"}else{b"N"}).is_err() || stream.flush().is_err(){return}
                        continue;
                    }
                    let align = line == b"align\n";
                    if (align && !can_align) || out.send(line).is_err() { return; }
                    if !align { break; }
                    can_align = false;
                }
            }
        });
        Ok(Self {
            #[cfg(test)]
            ready,
            marks: Vec::new(),
            child,
            audio,
            replies,
            italian,
            dialog,
            failed: false,
        })
    }

    pub(crate) fn hear(&mut self, wav: Vec<u8>, stop: &AtomicBool) -> Result<String, String> {
        if wav.len() <= 44 || wav.len() > 2_000_000 || !wav.starts_with(b"RIFF") {
            return Err("Keine gültige Aufnahme.".into());
        }
        self.exchange(wav,stop)
    }

    fn exchange(&mut self, wav: Vec<u8>, stop: &AtomicBool) -> Result<String, String> {
        self.tracked_exchange(wav, stop, |_| {})
    }

    fn tracked_exchange(&mut self, wav: Vec<u8>, stop: &AtomicBool, mut progress: impl FnMut(Phase)) -> Result<String, String> {
        let failure = "Die lokale Spracherkennung konnte die Aufnahme nicht umwandeln.";
        if self.failed || stop.load(Ordering::Acquire) {
            return Err(failure.into());
        }
        self.failed = true;
        self.audio.try_send(wav).map_err(|_| failure)?;
        let since = Instant::now();
        loop {
            if stop.load(Ordering::Acquire) {
                return Err("Diktat beendet.".into());
            }
            if since.elapsed() >= Duration::from_secs(60) {
                return Err("Zeitlimit für das lokale Diktat erreicht.".into());
            }
            match self.replies.recv_timeout(Duration::from_millis(50)) {
                Ok(line) if line == b"align\n" => progress(Phase::Align),
                Ok(line) => {
                    let (s, other, uncertain, marks): (String, Option<String>, bool,Vec<u32>) =
                        serde_json::from_slice(&line)
                            .map_err(|_| "Lokales Diktat konnte nicht gelesen werden.")?;
                    self.failed = false;
                    self.marks.clear();
                    let text = transcript(s, other, uncertain, self.italian)?;
                    if self.dialog {
                        check_spoken_selection(&text, self.italian)?;
                    }
                    self.marks = marks;
                    return Ok(text);
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => return Err(failure.into()),
                Err(mpsc::RecvTimeoutError::Timeout) => (),
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Phase {
    OpenAi,
    Local,
    Verify,
    Align,
}

pub(crate) struct Dialog {
    local: Option<Session>,
    api: Option<crate::konto::transkription::Speech>,
    italian: bool,
    pub failed: bool,
}

impl Dialog {
    pub fn start(prepared: Preparation, italian: bool, online: bool) -> Result<Self,String> {
        let api = online.then(|| crate::konto::transkription::Speech::new(italian)).transpose()?;
        let cabinets=prepared.cabinets && !online;
        let session = prepared.activate(italian);
        let local = if online { session.ok() } else { Some(session?) };
        // Erst nach Aktivierung. Small während der Aufnahme für lokale
        // Möbelaufträge oder die deutsche Online-Gegenprobe vorbereiten.
        if cabinets || online && !italian {
            if let Some(session) = &local {
                let _ = session.audio.try_send(if cabinets{b"FURN".to_vec()}else{Vec::new()});
            }
        }
        Ok(Self { local, api, italian, failed:false })
    }

    #[cfg(test)]
    pub fn hear(&mut self, wav:Vec<u8>, stop:&AtomicBool) -> Result<(String,Vec<u32>),String> {
        let mut steps = Vec::new();
        let start = Instant::now();
        let result = self.hear_tracked(wav, stop, |phase| steps.push((phase,start.elapsed().as_millis())));
        println!("Diktat · Beginn je Schritt in ms {steps:?} · gesamt {} ms",start.elapsed().as_millis());
        result
    }

    pub fn hear_tracked(&mut self, wav:Vec<u8>, stop:&AtomicBool, mut progress: impl FnMut(Phase)) -> Result<(String,Vec<u32>),String> {
        if let Some(api) = &self.api {
            // Ein API-Fehler stoppt die Sitzung. Keine Wiederholung und
            // kein Versand der folgenden, schon gepufferten Aufnahmen.
            self.failed=true;
            progress(Phase::OpenAi);
            let text=api.hear(&wav,stop)?;
            self.failed=false;
            return self.align_external(wav,text,stop,progress);
        }
        let local=self.local.as_mut().ok_or("Whisper fehlt.")?;
        progress(Phase::Local);
        let result=local.hear(wav,stop);
        self.failed=local.failed;
        Ok((result?,std::mem::take(&mut local.marks)))
    }

    // GPT-Live und GPT Transcribe nutzen dieselbe lokale Zeigeprüfung.
    // Dieser Pfad überträgt kein Audio.
    pub(crate) fn align_external(&mut self, wav:Vec<u8>, text:String, stop:&AtomicBool,
        mut progress: impl FnMut(Phase)) -> Result<(String,Vec<u32>),String> {
            check_spoken_selection(&text,self.italian)?;
            // Reine Sprachbefehle brauchen keinen lokalen Durchlauf.
            let cabinet=crate::moebel::schrank::pointed(&text);
            if !cabinet && !needs_pointer(&text) { return Ok((text,Vec::new())); }
            let join=verbindung::Join::parse(&text);
            let count=if cabinet {1} else {join.map_or_else(|| {
                text.to_lowercase().split(|c:char| !c.is_alphanumeric()).filter(|w|
                    matches!(*w,"wand"|"mauer"|"parete"|"muro"|"tür"|"fenster"|"porta"|"finestra")).count()
            }, verbindung::Join::count)};
            if count==0 { return Ok((text,Vec::new())); }
            let missing=if self.italian {"Tempi non disponibili. Indica di nuovo l’oggetto."}
                else {"Zeigezeiten fehlen. Bitte erneut zeigen."};
            // GPT liefert den Wortlaut. Lokale Zuordnung und Veto bei
            // akustisch mehrdeutigen deutschen Verbindungsbefehlen.
            let mut input=Vec::with_capacity(wav.len()+text.len()+8);
            let verify=join.is_some() && text.to_lowercase().contains("verbind");
            progress(if verify { Phase::Verify } else { Phase::Align });
            let local=self.local.as_mut().ok_or(missing)?;
            input.extend_from_slice(if verify {b"JOIN"} else {b"TIME"});
            input.extend_from_slice(&(text.len() as u32).to_le_bytes());
            input.extend_from_slice(text.as_bytes());
            input.extend_from_slice(&wav);
            let result=local.tracked_exchange(input,stop,progress);
            self.failed=local.failed;
            if result?!=text { return Err(missing.into()); }
            if local.marks.len()!=count {
                local.marks.clear();
                if verify {
                    return Err("Wandverbindung akustisch nicht eindeutig. Bitte noch einmal zeigen und sprechen.".into());
                }
                return Err(missing.into());
            }
            Ok((text,std::mem::take(&mut local.marks)))
    }
}

fn needs_pointer(text: &str) -> bool {
    let text=text.to_lowercase();
    text.split(|c:char| !c.is_alphanumeric()).any(|w|
        matches!(w,"diese"|"dieser"|"dieses"|"diesem"|"questa"|"questo"|"hier"|"verbinde"|"verbinden"|"collega"|"unisci"
            |"ausgewählte"|"ausgewählten"|"markierte"|"markierten"|"selezionata"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn speech_queue_selection_needs_a_timestamp_without_a_join() {
        for line in ["Die ausgewählte Wand.", "Die markierte Wand soll eine Innenwand sein.",
                     "La parete selezionata.", "Annulla l’ultima modifica IA alla parete selezionata."] {
            assert!(super::needs_pointer(line));
        }
        assert!(!super::needs_pointer("Und die Bezugslinie spiegeln."));
    }
    use super::*;
    #[cfg(windows)]
    #[test]
    #[ignore = "Lokale Gegenprobe mit synthetischer Stimme, ohne API"]
    fn local_veto_on_false_join() -> Result<(),String> {
        let mut session=Session::start(false,true)?;
        session.audio.try_send(Vec::new()).map_err(|_| "Vorbereitung fehlgeschlagen")?;
        let line="Diese Wand mit dieser Wand verbinden.";
        for (spoken,apply) in [
            (line,true),
            ("Diese Wand mit dieser Wand verhindern.",false),
            ("Diese Wand nicht mit dieser Wand verbinden.",false),
        ] {
            let audio=crate::begleitung::test_speech_sample(spoken);
            let mut input=b"JOIN".to_vec();
            input.extend_from_slice(&(line.len() as u32).to_le_bytes());
            input.extend_from_slice(line.as_bytes());
            input.extend_from_slice(&audio);
            let mut phases = Vec::new();
            let text=session.tracked_exchange(input,&AtomicBool::new(false),|p| phases.push(p))?;
            assert_eq!(phases, if apply { vec![Phase::Align] } else { vec![] });
            assert_eq!(text,line);
            println!("{spoken} → {:?}",session.marks);
            assert_eq!(session.marks.len(),if apply {2} else {0});
        }
        let line="Verbinde die ausgewählte Wand mit dieser Wand.";
        let mut input=b"JOIN".to_vec();
        input.extend_from_slice(&(line.len() as u32).to_le_bytes());
        input.extend_from_slice(line.as_bytes());
        input.extend_from_slice(&crate::begleitung::test_speech_sample(
            "Erneuere die ausgewählte Wand mit dieser Wand."));
        session.exchange(input,&AtomicBool::new(false))?;
        assert!(session.marks.is_empty());
        Ok(())
    }
    #[test]
    fn standby_transfers_once_and_releases_idle_workers() {
        let (done, dropped) = mpsc::channel();
        struct Guard(mpsc::Sender<()>);
        impl Drop for Guard {
            fn drop(&mut self) { let _ = self.0.send(()); }
        }
        let idle = Standby::spawn(Duration::ZERO, move || Some(Guard(done))).unwrap();
        dropped.recv_timeout(Duration::from_secs(3)).unwrap();
        assert!(idle.take().is_none());
        let (tx, rx) = mpsc::channel();
        let reserved = Standby::spawn(Duration::from_secs(5), move || Some(Guard(tx))).unwrap();
        drop(reserved);
        rx.recv_timeout(Duration::from_secs(3)).unwrap();
        let ready = Standby::spawn(Duration::from_secs(5), || Some(42)).unwrap();
        assert_eq!(ready.take(), Some(42));
        assert_eq!(Standby::<u8>::spawn(Duration::from_secs(1), || None).unwrap().take(), None);
    }

    #[test]
    fn ambiguous_network_selection_is_never_autocorrected() {
        for text in ["Die erste Reitung.", "zweite Zeitung", "Die dritte Lipie!"] {
            assert!(check_spoken_selection(text, false)
                .unwrap_err()
                .starts_with("Auftrag unklar"));
        }
        assert!(check_spoken_selection("La prima linda.", true).is_err());
        for text in [
            "Die erste Leitung.", "Die zweite Trasse", "Erste Linie", "Die erste Wand.",
            "Welche Zeitung liest du?", "Die erste Leistung", "Erste Variante",
        ] {
            assert!(check_spoken_selection(text, false).is_ok());
        }
        assert!(check_spoken_selection("La prima linea.", true).is_ok());
    }

    #[test]
    fn ambiguous_measures_never_become_commands() {
        for it in [true, false] {
            let e = transcript("90 cm".into(), Some("96 cm".into()), false, it).unwrap_err();
            assert!(e.contains("90 cm") && e.contains("96 cm"));
            assert!(transcript(String::new(), None, false, it).is_err());
            let e =
                transcript("Spiegeln".into(), Some("Nicht spiegeln".into()), true, it).unwrap_err();
            assert!(e.contains("Nicht spiegeln") && !e.contains("Maße") && !e.contains("Misure"));
        }
    }
}

// Auch mehrere Whisper-Durchläufe können denselben falschen Anlaut liefern.
// Bei kurzen Auswahlen keine ähnlich klingenden Netzelemente erraten.
fn check_spoken_selection(text: &str, it: bool) -> Result<(), String> {
    let lower = text.to_lowercase();
    let tokens: Vec<_> = lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|s| !s.is_empty())
        .collect();
    let (ordinal, noun) = match tokens.as_slice() {
        [n, word] | ["die" | "la", n, word] => (*n, *word),
        _ => return Ok(()),
    };
    let terms: &[&str] = match (it, ordinal) {
        (false, "erste" | "zweite" | "dritte" | "vierte" | "fünfte" | "sechste"
            | "siebte" | "achte" | "neunte" | "zehnte" | "letzte") => &["leitung", "linie", "trasse"],
        (true, "prima" | "seconda" | "terza" | "quarta" | "quinta" | "sesta"
            | "settima" | "ottava" | "nona" | "decima" | "ultima") => &["linea", "tratta"],
        _ => return Ok(()),
    };
    if terms.iter().any(|term| {
        term.chars().count() == noun.chars().count()
            && term.chars().zip(noun.chars()).filter(|(a, b)| a != b).count() == 1
    }) {
        return Err(if it {
            format!("Comando incerto. «{text}» non inviato. Ripeti il nome dell’elemento o indica il numero.")
        } else {
            format!("Auftrag unklar. „{text}“ nicht gesendet. Bitte Bauteil erneut nennen oder Nummer angeben.")
        });
    }
    Ok(())
}

fn transcript(
    s: String,
    other: Option<String>,
    uncertain: bool,
    italian: bool,
) -> Result<String, String> {
    if let Some(other) = other {
        if uncertain {
            return Err(if italian {
                format!("Comando incerto. Frase non inviata. Ripeti o scrivi. «{s}» / «{other}»")
            } else {
                format!("Auftrag unklar. Satz nicht gesendet. Bitte wiederholen oder tippen. „{s}“ / „{other}“")
            });
        }
        return Err(if italian {
            format!("Misure discordanti. Frase non inviata. Ripeti o scrivi. «{s}» / «{other}»")
        } else {
            format!("Maße widersprüchlich. Satz nicht gesendet. Bitte wiederholen oder tippen. „{s}“ / „{other}“")
        });
    }
    if s.is_empty() {
        Err("Keine Sprache erkannt. Erneut diktieren oder tippen.".into())
    } else {
        Ok(s)
    }
}
pub fn aufnehmen() -> Result<String, String> {
    aufnehmen_mit_sprache(false)
}
pub fn aufnehmen_mit_sprache(italian: bool) -> Result<String, String> {
    files()?;
    transkript_mit_sprache(crate::mikro::aufnehmen()?, italian)
}
