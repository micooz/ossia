% Interactive geometry is emitted only into derived SVG sources.
#(define ossia-origins (make-hash-table))
#(define (ossia-set-origin kind source)
   (lambda (context)
     (let* ((staff (or (ly:context-find context 'Staff) context))
            (origins (hashq-ref ossia-origins staff '())))
       (hashq-set! ossia-origins staff (acons kind source origins)))))

#(define (ossia-origin-for staff kind)
   (or (and staff (assq-ref (hashq-ref ossia-origins staff '()) kind))
       (and (memq kind '(InstrumentName ShortInstrumentName))
            (let ((matches
                    (apply append
                           (hash-map->list
                             (lambda (key value)
                               (filter (lambda (entry) (eq? (car entry) kind)) value))
                             ossia-origins))))
              (and (= (length matches) 1) (cdr (car matches)))))))

#(define (ossia-piece-kind kind piece)
   (if (eq? kind 'InstrumentName)
       (let* ((left-bound (ly:spanner-bound piece LEFT))
              (left-moment (ly:grob-property left-bound 'when)))
         (if (moment<=? left-moment ZERO-MOMENT) 'InstrumentName 'ShortInstrumentName))
       kind))

#(define (ossia-note-head-name? name)
   (memq name '(NoteHead TabNoteHead)))

#(define (ossia-note-head? grob)
   (ossia-note-head-name? (grob::name grob)))

#(define (ossia-origin grob)
   (let loop ((cause (ly:grob-property grob 'cause)) (depth 0))
     (cond ((> depth 8) #f)
           ((ly:stream-event? cause) (ly:event-property cause 'origin #f))
           ((ly:grob? cause) (loop (ly:grob-property cause 'cause) (1+ depth)))
           (else #f))))

% Grob identities refer to engraving objects, including shared stems and beams.
#(define ossia-grob-ids (make-hash-table))
#(define ossia-next-id 0)
#(define ossia-mark-owners (make-hash-table))
#(define ossia-attachments (make-hash-table))
#(define ossia-graces (make-hash-table))
#(define ossia-neighbors (make-hash-table))

#(define (ossia-fermata? event)
   (and (ly:stream-event? event)
        (memq (ly:event-property event 'articulation-type #f)
              '(fermata shortfermata longfermata veryshortfermata verylongfermata
                henzeshortfermata henzelongfermata))))

#(define (ossia-ornament event)
   (let ((name (and (ly:stream-event? event)
                    (ly:event-property event 'articulation-type #f))))
     (and (memq name '(mordent prall prallmordent downprall prallup
                      prallprall turn reverseturn trill))
          name)))

#(define (ossia-neighbor-context context pitch step)
   (let* ((degree (+ (ly:pitch-notename pitch) step))
          (octave (+ (ly:pitch-octave pitch) (floor (/ degree 7))))
          (name (modulo degree 7))
          (neighbor (ly:make-pitch octave name))
          (local (assoc-get (cons octave name) (ly:context-property context 'localAlterations '())))
          (key (find-pitch-entry (ly:context-property context 'keyAlterations '()) neighbor #t #f))
          (alteration (cond
                        ((and (pair? local) (number? (car local))
                              (eqv? (cadr local) (ly:context-property context 'currentBarNumber)))
                         (car local))
                        (key (cdr key))
                        (else 0))))
     (- (* 2 (ly:pitch-tones (ly:make-pitch octave name alteration)))
        (* 2 (ly:pitch-tones pitch)))))

#(define (ossia-ornament-metadata kind grob cause)
   (cond
     ((ossia-note-head-name? kind)
      (let ((grace (and (ly:stream-event? cause)
                        (ly:event-property cause 'ossia-grace-kind #f))))
        (if grace (symbol->string grace) (hashq-ref ossia-neighbors grob ""))))
     ((memq kind '(Script MultiMeasureRestScript))
      (let ((ornament (ossia-ornament cause)))
        (cond (ornament (symbol->string ornament))
              ((ossia-fermata? cause) "fermata")
              (else ""))))
     ;; A broken span has one printed piece per system but only one attack.
     ((eq? kind 'TrillSpanner)
      (if (unbroken-or-first-broken-spanner? grob) "trill" ""))
     ((and (memq kind '(Beam StemTremolo)) (ly:stream-event? cause)
           (or (ly:in-event-class? cause 'tremolo-span-event)
               (ly:in-event-class? cause 'tremolo-event)))
      (format #f "tremolo,~a,~a" (ly:event-property cause 'repeat-count 0)
              (ly:event-property cause 'tremolo-type 0)))
     ((eq? kind 'Arpeggio)
      (if (eqv? (ly:grob-property grob 'arpeggio-direction) DOWN) "down" "up"))
     (else "")))

#(define (ossia-id grob)
   (or (hashq-ref ossia-grob-ids grob)
       (begin
         (set! ossia-next-id (1+ ossia-next-id))
         (hashq-set! ossia-grob-ids grob (number->string ossia-next-id))
         (number->string ossia-next-id))))

#(define (ossia-grobs value)
   (cond ((ly:grob? value) (list value))
         ((ly:grob-array? value) (ly:grob-array->list value))
         ((pair? value) (append (ossia-grobs (car value)) (ossia-grobs (cdr value))))
         (else '())))

#(define (ossia-owner-heads grob depth)
   (if (> depth 5) '()
       (cond ((ossia-note-head? grob) (list grob))
             ((memq (grob::name grob) '(Script Fingering TextScript))
              (hashq-ref ossia-attachments grob '()))
             (else (delete-duplicates
             (append
               (hashq-ref ossia-attachments grob '())
               (if (memq (grob::name grob) '(Flag StemTremolo))
                   (append-map (lambda (parent) (ossia-owner-heads parent (1+ depth)))
                               (ossia-grobs (ly:grob-parent grob X)))
                   '())
               (if (eq? (grob::name grob) 'Tie)
                   (filter (lambda (g) (and (ly:grob? g) (ossia-note-head? g)))
                           (list (ly:spanner-bound grob LEFT) (ly:spanner-bound grob RIGHT)))
                   '())
               (hashq-ref ossia-mark-owners grob '())
               (append-map
                 (lambda (key)
                   (append-map (lambda (child) (ossia-owner-heads child (1+ depth)))
                               (ossia-grobs (ly:grob-object grob key))))
                 '(note-heads heads stem stems side-support-elements)))
             eq?)))))

#(define (ossia-graphic stil id owners)
   (ly:make-stencil
     `(output-attributes ((data-ossia-graphic . ,id)
                          (data-ossia-owners . ,(string-join (map ossia-id owners) ",")))
                         ,(ly:stencil-expr stil))
     (ly:stencil-extent stil X) (ly:stencil-extent stil Y)))

#(define ossia-after-grace-origins (make-hash-table))
#(define ossia-last-main-heads (make-hash-table))
#(define (ossia-origin-key origin)
   (and (ly:input-location? origin)
        (format #f "~a" (ly:input-file-line-char-column origin))))

#(set-object-property! 'ossia-grace-kind 'music-type? symbol?)
#(define (ossia-grace-function name kind)
   (let ((original (ly:music-function-extract (ly:parser-lookup name))))
     (define-music-function (music) (ly:music?)
       (original
         (music-map
           (lambda (note)
             (when (music-is-of-type? note 'note-event)
               (ly:music-set-property! note 'ossia-grace-kind kind))
             note)
           (ly:music-deep-copy music))))))

appoggiatura = #(ossia-grace-function 'appoggiatura 'appoggiatura)
acciaccatura = #(ossia-grace-function 'acciaccatura 'acciaccatura)
slashedGrace = #(ossia-grace-function 'slashedGrace 'acciaccatura)

#(define ossia-original-after-grace
   (ly:music-function-extract (ly:parser-lookup 'afterGrace)))
afterGrace =
#(define-music-function (fraction main grace) ((scale?) ly:music? ly:music?)
   (music-map
     (lambda (music)
       (let ((key (ossia-origin-key (ly:music-property music 'origin))))
         (when key (hash-set! ossia-after-grace-origins key #t)))
       music)
     grace)
   (ossia-original-after-grace fraction main grace))

#(define (ossia-curve-point controls t)
   (let* ((u (- 1 t))
          (weights (list (* u u u) (* 3 u u t) (* 3 u t t) (* t t t))))
     (cons (apply + (map (lambda (p w) (* (car p) w)) controls weights))
           (apply + (map (lambda (p w) (* (cdr p) w)) controls weights)))))

#(define (ossia-hit-stencils grob x y url)
   (let* ((kind (grob::name grob))
          (controls (ly:grob-property grob 'control-points '()))
          (steps (max 2 (min 512 (inexact->exact (ceiling (/ (- (cdr x) (car x)) 0.35))))))
          (paths
            (cond
              ((and (memq kind '(Slur PhrasingSlur Tie)) (list? controls) (= (length controls) 4))
               (list (map (lambda (i) (ossia-curve-point controls (/ i steps))) (iota (1+ steps)))))
              ((eq? kind 'Hairpin)
               (let* ((middle (/ (+ (car y) (cdr y)) 2))
                      (cresc (= (ly:grob-property grob 'grow-direction RIGHT) RIGHT))
                      (point (cons (if cresc (car x) (cdr x)) middle))
                      (edge (if cresc (cdr x) (car x))))
                 (map (lambda (height)
                        (map (lambda (i)
                               (let ((t (/ i steps)))
                                 (cons (+ (* (- 1 t) (car point)) (* t edge))
                                       (+ (* (- 1 t) middle) (* t height)))))
                             (iota (1+ steps))))
                      (list (car y) (cdr y)))))
              (else '())))
          (hit-url (string-append "ossia-hit:" (substring url 6))))
     (append-map
       (lambda (points)
         (map (lambda (a b)
                (let ((bx (cons (- (min (car a) (car b)) 0.2) (+ (max (car a) (car b)) 0.2)))
                      (by (cons (- (min (cdr a) (cdr b)) 0.2) (+ (max (cdr a) (cdr b)) 0.2))))
                  (ly:make-stencil `(url-link ,hit-url ,bx ,by) bx by)))
              (drop-right points 1) (cdr points)))
       paths)))

#(define (ossia-nested-origin? expr)
   (cond ((pair? expr)
          (or (eq? (car expr) 'grob-cause)
              (eq? (car expr) 'no-origin)
              (ossia-nested-origin? (car expr))
              (ossia-nested-origin? (cdr expr))))
         ((vector? expr)
          (any ossia-nested-origin? (vector->list expr)))
         (else #f)))

#(define (ossia-playback-kind? kind)
   (memq kind '(NoteHead TabNoteHead Rest MultiMeasureRest Stem Beam Flag Dots Accidental
                AccidentalCautionary StemTremolo Slur PhrasingSlur Tie Hairpin)))

#(define (ossia-box kind stil url id owners . context)
   (if (ly:stencil? stil)
       (let ((x (ly:stencil-extent stil X)) (y (ly:stencil-extent stil Y)))
         (if (and (< (car x) (cdr x)) (< (car y) (cdr y)))
             (let* ((hits (if (pair? context) (ossia-hit-stencils (car context) x y url) '()))
                    (graphic (if (and (not (ossia-playback-kind? kind))
                                     (ossia-nested-origin? (ly:stencil-expr stil)))
                                 '()
                                 (list (ossia-graphic stil id owners))))
                    (combined (apply ly:stencil-add (append (list (ly:make-stencil `(url-link ,url ,x ,y) x y)) graphic hits))))
               (ly:make-stencil (ly:stencil-expr combined) x y))
             stil))
       stil))

#(define-markup-command (ossiaHeader layout props kind source arg)
   (string? string? markup?)
   (let ((id (string-append "header-" (string-join (string-split source #\:) "-"))))
     (ossia-box kind (interpret-markup layout props arg)
                (format #f "ossia:~a:-1:s~a:~a:" kind source id) id '())))

#(define (ossia-header-value kind source value)
   (if (markup? value) (make-ossiaHeader-markup kind source value) value))

% Imported scores can put an ornament on a spacer in a parallel voice.
% Only a single simultaneous head on this staff is unambiguous.
#(define (ossia-parallel-head voice timestep)
   (let* ((staff (ly:context-find voice 'Staff))
          (matches (filter (lambda (entry)
                             (and staff (ossia-note-head? (car entry))
                                  (eq? staff (ly:context-find (cdr entry) 'Staff))))
                           timestep)))
     (if (= (length matches) 1) (list (caar matches)) '())))

#(define (ossia-engraver context)
   (let ((staves '()) (timestep '()))
     (make-engraver
       (acknowledgers
         ((grob-interface engraver grob source-engraver)
          (let* ((kind (grob::name grob))
                 (staff (ly:context-find (ly:translator-context source-engraver) 'Staff)))
            (when (and staff (not (memq staff staves)))
              (set! staves (append staves (list staff))))
            (set! timestep (cons (cons grob (ly:translator-context source-engraver)) timestep))
            (when (memq kind '(Stem Beam Flag Dots Accidental AccidentalCautionary StemTremolo
                              NoteHead TabNoteHead Rest MultiMeasureRest Clef KeySignature
                              TimeSignature DynamicText TextScript TextSpanner TrillSpanner Script MultiMeasureRestScript
                              Fingering Arpeggio RehearsalMark MetronomeMark Slur PhrasingSlur
                              Hairpin Tie TextMark SectionLabel BarLine ChordName
                              InstrumentName ShortInstrumentName))
              (let* ((original (ly:grob-property-data grob 'stencil))
                     (cause (ly:grob-property grob 'cause))
                     (head? (and (ossia-note-head-name? kind) (ly:stream-event? cause)))
                     (drum (and head? (ly:event-property cause 'drum-type #f)))
                     (pitch (and head? (if drum (assoc-get drum midiDrumPitches #f)
                                           (ly:event-property cause 'pitch #f))))
                     (moment (ly:context-current-moment (ly:translator-context source-engraver)))
                     (note (if (ly:pitch? pitch)
                               (format #f "~a,~a,~a,~a,~a~a"
                                 (exact->inexact (+ 60 (ly:pitch-semitones pitch)))
                                 (ly:moment-main-numerator moment) (ly:moment-main-denominator moment)
                                 (ly:moment-grace-numerator moment) (ly:moment-grace-denominator moment)
                                 (if drum (format #f ",~a" drum) ""))
                               ""))
                     (duration (and (ly:stream-event? cause)
                                    (ly:event-property cause 'duration #f)))
                     (length (and (ly:duration? duration) (ly:duration->moment duration)))
                     (timing (if (and length (or (ossia-note-head-name? kind)
                                                 (= 0 (ly:moment-grace-numerator moment))))
                                 (format #f "~a,~a,~a,~a,~a"
                                   (ly:moment-main-numerator moment) (ly:moment-main-denominator moment)
                                   (ly:moment-main-numerator length) (ly:moment-main-denominator length)
                                   (ly:duration-dot-count duration))
                                 ""))
                     (staff-index (if staff (list-index (lambda (s) (eq? s staff)) staves) -1))
                     (origin (ossia-origin grob))
                     (where (and (ly:input-location? origin)
                                 (let ((location (ly:input-file-line-char-column origin)))
                                   (and (string-suffix? "score.ly" (car location)) location)))))
                (ossia-id grob)
                (ly:grob-set-property! grob 'stencil
                  (lambda (piece)
                    (let* ((piece-kind (ossia-piece-kind kind piece))
                           (explicit (ossia-origin-for staff piece-kind))
                           (location (cond (explicit (string-append "s" explicit))
                                           (where (format #f "~a:~a" (cadr where) (caddr where)))
                                           (else "-1:-1")))
                           (url (format #f "ossia:~a:~a:~a" piece-kind staff-index location))
                           (owners (cond
                                     ((eq? kind 'TrillSpanner)
                                      (hashq-ref ossia-attachments grob '()))
                                     ((eq? kind 'Tie)
                                      (filter ly:grob? (list (ly:spanner-bound grob LEFT) (ly:spanner-bound grob RIGHT))))
                                     ((eq? kind 'MultiMeasureRestScript)
                                      (let ((rest (ly:grob-parent piece X)))
                                        (if (and (ly:grob? rest) (eq? (grob::name rest) 'MultiMeasureRest))
                                            (list (ly:grob-original rest)) '())))
                                     ((eq? kind 'Arpeggio)
                                      (delete-duplicates
                                        (append-map (lambda (stem) (ossia-owner-heads stem 0))
                                                    (ossia-grobs (ly:grob-object piece 'stems)))
                                        eq?))
                                     (else (ossia-owner-heads piece 0))))
                           (id (ossia-id piece))
                           (related (cond
                                      ((ossia-note-head-name? kind) (hashq-ref ossia-attachments grob '()))
                                      ((and (eq? kind 'MultiMeasureRest) (not (eq? piece grob))) (list grob))
                                      (else '())))
                           (metadata (string-append url ":" id ":" (string-join (map ossia-id owners) ",") ":" (string-join (map ossia-id related) ",") ":" note ":" timing ":" (ossia-ornament-metadata kind piece cause))))
                      (ossia-box kind (ly:unpure-call original piece) metadata id owners piece)))))))))
       ((stop-translation-timestep engraver)
        ;; Dots and accidentals are linked after head acknowledgement. Index
        ;; them once in creation order so shared marks keep newest owners first.
        (for-each
          (lambda (entry)
            (let ((head (car entry)))
              (when (ossia-note-head? head)
                (for-each
                  (lambda (key)
                    (let ((mark (ly:grob-object head key)))
                      (when (ly:grob? mark)
                        (hashq-set! ossia-mark-owners mark
                          (cons head (hashq-ref ossia-mark-owners mark '()))))))
                  '(accidental-grob dot)))))
          (reverse timestep))
        (let ((voices (delete-duplicates (map cdr timestep) eq?)))
          (for-each
            (lambda (voice)
              (let* ((items (map car (filter (lambda (entry) (eq? voice (cdr entry))) timestep)))
                     (heads (filter ossia-note-head? items))
                     (grace? (not (= 0 (ly:moment-grace-numerator (ly:context-current-moment voice)))))
                     (pending (hashq-ref ossia-graces voice '()))
                     (after? (any (lambda (head)
                                    (let ((key (ossia-origin-key (ossia-origin head))))
                                      (and key (hash-ref ossia-after-grace-origins key #f)))) heads)))
                (when (pair? heads)
                  (if grace?
                      (if after?
                          (for-each
                            (lambda (main)
                              (hashq-set! ossia-attachments main (append (hashq-ref ossia-attachments main '()) heads)))
                            (hashq-ref ossia-last-main-heads voice '()))
                          (hashq-set! ossia-graces voice (append pending heads)))
                      (begin
                        (for-each (lambda (head) (hashq-set! ossia-attachments head pending)) heads)
                        (hashq-set! ossia-graces voice '())
                        (hashq-set! ossia-last-main-heads voice heads))))
                (for-each
                  (lambda (grob)
                    (when (memq (grob::name grob) '(Script Fingering TextScript TrillSpanner))
                      (let* ((event (ly:grob-property grob 'cause))
                             (trill? (eq? (grob::name grob) 'TrillSpanner))
                             (auxiliary (and trill? (ly:stream-event? event)
                                             (ly:event-property event 'pitch #f)))
                             (rhythmic (if (ossia-fermata? event)
                                           (append heads (filter
                                             (lambda (item) (memq (grob::name item) '(Rest MultiMeasureRest)))
                                             items))
                                           heads))
                             (specific (filter
                               (lambda (head)
                                 (let ((cause (ly:grob-property head 'cause)))
                                   (and (ly:stream-event? cause)
                                        (memq event (ly:event-property cause 'articulations '())))))
                               rhythmic))
                             (owners
                               (cond
                                 ((pair? specific) specific)
                                 ((pair? rhythmic) rhythmic)
                                 ((and (not grace?) (or trill? (ossia-ornament event))
                                       (not (any (lambda (item)
                                                   (memq (grob::name item) '(Rest MultiMeasureRest)))
                                                 items)))
                                  (ossia-parallel-head voice timestep))
                                 (else '()))))
                        (hashq-set! ossia-attachments grob owners)
                        (when (and (not grace?) (or trill? (ossia-ornament event)))
                          (for-each
                            (lambda (head)
                              (let* ((pitch (ly:event-property (ly:grob-property head 'cause) 'pitch #f))
                                     (staff (or (ly:context-find voice 'Staff) voice)))
                                (when (ly:pitch? pitch)
                                  (hashq-set! ossia-neighbors head
                                    (format #f "~a,~a"
                                      (exact->inexact (ossia-neighbor-context staff pitch -1))
                                      (exact->inexact
                                        (if (ly:pitch? auxiliary)
                                            (* 2 (- (ly:pitch-tones auxiliary) (ly:pitch-tones pitch)))
                                            (ossia-neighbor-context staff pitch 1))))))))
                            owners)))))
                  items)))
            voices))
        (set! timestep '())))))

\layout { \context { \Score \consists #ossia-engraver } }
