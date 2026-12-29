#pragma once
typedef enum { Aim=1, Pulse=2, Hold=3, Pause=4, Reset=5, Quality=6, Trim=7, Export=8, Clear=9, Volume=10, Wheel=11, MouseHold=13, AlbumBack=14 } Operation;
enum { KeyUp=1,KeyDown=2,KeyLeft=4,KeyRight=8,KeyOk=16,KeyBack=32,KeySub=64,Click=128,Secondary=256 };
void mx_start(const char *,const char *,int);
void mx_input(int,int,int);
void mx_answer(const char *);
void mx_file(const char *);
int mx_note(unsigned char *,unsigned long);
const unsigned char *mx_frame(unsigned int *, unsigned int *,const void **);
int mx_album_exit(const void *);
int mx_page_list(const void *);
void mx_release(const void *);
void mx_sound(float *,unsigned long);
static inline void sendKey(int key){mx_input(Pulse,key,0);}
