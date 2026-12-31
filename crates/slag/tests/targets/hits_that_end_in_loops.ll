target datalayout = "e-m:e-p:32:32-i1:32-i8:32-i16:32-i32:32-i64:64-f16:32-f32:32-f64:64-n8:16:32:64"
target triple = "dxil-ms-dx"

%"class.RWStructuredBuffer<unsigned int>" = type { i32 }
%struct.Seen_0 = type { i32 }
%struct.BuiltInTriangleIntersectionAttributes_0 = type { <2 x float> }
%dx.types.Handle = type { i8* }
%dx.types.ResRet.i32 = type { i32, i32, i32, i32, i32 }

@opacity = external constant %"class.RWStructuredBuffer<unsigned int>", align 4

; Function Attrs: nounwind readnone
declare i32 @dx.op.primitiveIndex.i32(i32) #0

; Function Attrs: nounwind readonly
declare %dx.types.Handle @"dx.op.createHandleForLib.class.RWStructuredBuffer<unsigned int>"(i32, %"class.RWStructuredBuffer<unsigned int>") #1

; Function Attrs: nounwind readonly
declare %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32, %dx.types.Handle, i32, i32, i8, i32) #1

; Function Attrs: noreturn nounwind
declare void @dx.op.acceptHitAndEndSearch(i32) #2

; Function Attrs: noreturn nounwind
declare void @dx.op.ignoreHit(i32) #2

define void @main(%struct.Seen_0* %0, %struct.BuiltInTriangleIntersectionAttributes_0* %1) {
  %3 = load %"class.RWStructuredBuffer<unsigned int>", %"class.RWStructuredBuffer<unsigned int>"* @opacity, align 4
  %4 = call %dx.types.Handle @"dx.op.createHandleForLib.class.RWStructuredBuffer<unsigned int>"(i32 160, %"class.RWStructuredBuffer<unsigned int>" %3)  ; CreateHandleForLib(Resource)
  %5 = call i32 @dx.op.primitiveIndex.i32(i32 161)  ; PrimitiveIndex()
  br label %6

; <label>:6                                       ; preds = %29, %2
  %7 = phi i32 [ %5, %2 ], [ %30, %29 ]
  %8 = icmp ult i32 %7, 100
  br i1 %8, label %10, label %9

; <label>:9                                       ; preds = %6
  ret void

; <label>:10                                      ; preds = %6
  %11 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %4, i32 %7, i32 0, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %12 = extractvalue %dx.types.ResRet.i32 %11, 0
  %13 = icmp eq i32 %12, 7
  br i1 %13, label %14, label %15

; <label>:14                                      ; preds = %10
  br label %19

; <label>:15                                      ; preds = %10
  %16 = getelementptr %struct.Seen_0, %struct.Seen_0* %0, i32 0, i32 0
  %17 = load i32, i32* %16, align 4
  %18 = add i32 %17, 1
  store i32 %18, i32* %16, align 4
  br label %19

; <label>:19                                      ; preds = %15, %14
  %20 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %4, i32 %7, i32 0, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %21 = extractvalue %dx.types.ResRet.i32 %20, 0
  %22 = icmp ugt i32 %21, 200
  br i1 %22, label %23, label %24

; <label>:23                                      ; preds = %19
  call void @dx.op.acceptHitAndEndSearch(i32 156)  ; AcceptHitAndEndSearch()
  unreachable

; <label>:24                                      ; preds = %19
  %25 = call %dx.types.ResRet.i32 @dx.op.rawBufferLoad.i32(i32 139, %dx.types.Handle %4, i32 %7, i32 0, i8 1, i32 4)  ; RawBufferLoad(srv,index,elementOffset,mask,alignment)
  %26 = extractvalue %dx.types.ResRet.i32 %25, 0
  %27 = icmp eq i32 %26, 0
  br i1 %27, label %28, label %29

; <label>:28                                      ; preds = %24
  call void @dx.op.ignoreHit(i32 155)  ; IgnoreHit()
  unreachable

; <label>:29                                      ; preds = %24
  %30 = add i32 %7, 1
  br label %6
}

attributes #0 = { nounwind readnone }
attributes #1 = { nounwind readonly }
attributes #2 = { noreturn nounwind }

!llvm.ident = !{!0}
!dx.version = !{!1}
!dx.valver = !{!2}
!dx.shaderModel = !{!3}
!dx.resources = !{!4}
!dx.entryPoints = !{!8, !10}

!0 = !{!"slag"}
!1 = !{i32 1, i32 3}
!2 = !{i32 1, i32 8}
!3 = !{!"lib", i32 6, i32 3}
!4 = !{null, !5, null, null}
!5 = !{!6}
!6 = !{i32 0, %"class.RWStructuredBuffer<unsigned int>"* @opacity, !"opacity", i32 0, i32 0, i32 1, i32 12, i1 false, i1 false, i1 false, !7}
!7 = !{i32 1, i32 4}
!8 = !{null, !"", null, !4, !9}
!9 = !{i32 0, i64 16}
!10 = !{void (%struct.Seen_0*, %struct.BuiltInTriangleIntersectionAttributes_0*)* @main, !"main", null, null, !11}
!11 = !{i32 8, i32 9, i32 6, i32 4, i32 7, i32 8}
