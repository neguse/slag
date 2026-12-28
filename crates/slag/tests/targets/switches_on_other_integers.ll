target datalayout = "e-m:e-p:32:32-i1:32-i8:8-i16:16-i32:32-i64:64-f16:16-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.StructuredBuffer<long long>" = type { i64 }
%"class.StructuredBuffer<unsigned short>" = type { i16 }
%"class.StructuredBuffer<unsigned long long>" = type { i64 }
%"class.RWStructuredBuffer<int>" = type { i32 }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }
%dx.types.ResRet.i16 = type { i16, i16, i16, i16, i32 }

; Function Attrs: nounwind readnone
declare i32 @dx.op.threadId.i32(i32, i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @dx.op.createHandle(i32, i8, i32, i32, i1) #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: nounwind
declare void @dx.op.rawBufferStore.i32(i32, %dx.types.Handle, i32, i32, i32, i32, i32, i32, i8, i32) #2

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i16 @dx.op.rawBufferLoad.i16(i32, %dx.types.Handle, i32, i32, i8, i32) #1

define void @choose() {
  %1 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %2 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 1, i32 0, i32 0, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %3 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 1, i32 1, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %4 = call %dx.types.Handle @dx.op.createHandle(i32 57, i8 0, i32 2, i32 2, i1 false)  ; CreateHandle(resourceClass,rangeId,index,nonUniformIndex)
  %5 = call i32 @dx.op.threadId.i32(i32 93, i32 0)  ; ThreadId(component)
  %6 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %1, i32 %5, i32 0, i8 3, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %7 = extractvalue %dx.types.ResRet.i32 %6, 0
  %8 = extractvalue %dx.types.ResRet.i32 %6, 1
  %9 = zext i32 %7 to i64
  %10 = zext i32 %8 to i64
  %11 = shl i64 %10, 32
  %12 = or i64 %9, %11
  switch i64 %12, label %15 [
    i64 1, label %13
    i64 -7, label %13
    i64 4294967296, label %14
  ]

; <label>:13                                      ; preds = %0
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %2, i32 0, i32 0, i32 1, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  br label %16

; <label>:14                                      ; preds = %0
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %2, i32 0, i32 0, i32 2, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  br label %16

; <label>:15                                      ; preds = %0
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %2, i32 0, i32 0, i32 3, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  br label %16

; <label>:16                                      ; preds = %15, %14, %13
  %17 = call %dx.types.ResRet.i16 @dx.op.rawBufferLoad.i16(i32 139, %dx.types.Handle %3, i32 %5, i32 0, i8 1, i32 2)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %18 = extractvalue %dx.types.ResRet.i16 %17, 0
  switch i16 %18, label %21 [
    i16 -1, label %19
    i16 2, label %20
  ]

; <label>:19                                      ; preds = %16
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %2, i32 1, i32 0, i32 1, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  br label %22

; <label>:20                                      ; preds = %16
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %2, i32 1, i32 0, i32 2, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  br label %22

; <label>:21                                      ; preds = %16
  br label %22

; <label>:22                                      ; preds = %21, %20, %19
  %23 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %4, i32 %5, i32 0, i8 3, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %24 = extractvalue %dx.types.ResRet.i32 %23, 0
  %25 = extractvalue %dx.types.ResRet.i32 %23, 1
  %26 = zext i32 %24 to i64
  %27 = zext i32 %25 to i64
  %28 = shl i64 %27, 32
  %29 = or i64 %26, %28
  switch i64 %29, label %32 [
    i64 1, label %30
    i64 21474836480, label %31
  ]

; <label>:30                                      ; preds = %22
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %2, i32 2, i32 0, i32 1, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  br label %33

; <label>:31                                      ; preds = %22
  call void @dx.op.rawBufferStore.i32(i32 140, %dx.types.Handle %2, i32 2, i32 0, i32 2, i32 undef, i32 undef, i32 undef, i8 1, i32 4)  ; RawBufferStore(uav,index,elementOffset,value0,value1,value2,value3,mask,alignment)
  br label %33

; <label>:32                                      ; preds = %22
  br label %33

; <label>:33                                      ; preds = %32, %31, %30
  ret void
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!12}

!0 = !{!"slag"}
!1 = !{i32 1, i32 2}
!2 = !{i32 1, i32 8}
!3 = !{!"cs", i32 6, i32 2}
!4 = !{!5, !9, null, null}
!5 = !{!6, !7, !8}
!6 = !{i32 0, %"class.StructuredBuffer<long long>"* undef, !"wide", i32 0, i32 0, i32 1, i32 12, i32 0, !2}
!7 = !{i32 1, %"class.StructuredBuffer<unsigned short>"* undef, !"narrow", i32 0, i32 1, i32 1, i32 12, i32 0, !1}
!8 = !{i32 2, %"class.StructuredBuffer<unsigned long long>"* undef, !"kinds", i32 0, i32 2, i32 1, i32 12, i32 0, !2}
!9 = !{!10}
!10 = !{i32 0, %"class.RWStructuredBuffer<int>"* undef, !"result", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !11}
!11 = !{i32 1, i32 4}
!12 = !{void ()* @choose, !"choose", null, !4, !13}
!13 = !{i32 0, i64 9437232, i32 4, !14}
!14 = !{i32 1, i32 1, i32 1}
